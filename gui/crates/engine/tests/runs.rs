//! Whole runs, with shell scripts in place of the C++ programs.

// Clippy only knows `#[test]` functions as tests, not their helpers.
#![allow(clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use domain::Job;
use domain::analysis::{AnalysisForm, Noise};
use domain::circuit::Readout;
use domain::tools::{DeconvolutionForm, DiamondForm, ResamplingForm, Tracks};
use domain::views::{RunRecord, RunStatus};
use engine::{Config, Engine, EngineError};

struct Bench {
    tmp: tempfile::TempDir,
    engine: Engine,
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn config(root: &Path) -> Config {
    Config {
        data_dir: root.join("data"),
        examples_dir: None,
        bin_dir: root.join("bin"),
        backend: "tbb".into(),
        host_data_dir: Some("~/data/".into()),
    }
}

impl Bench {
    /// `script` is what every program does, started in the run's `build/`.
    fn new(script: &str) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        for program in ["analysis", "deconvolution", "resampling", "3Ddiamond"] {
            let file = tmp.path().join(format!("bin/{program}_tbb"));
            write(&file, &format!("#!/bin/sh\n{script}\n"));
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        for name in ["a.txt", "b.txt", "c.txt"] {
            write(
                &tmp.path().join("data/in").join(name),
                "0 1e-6\n1e-12 2e-6\n2e-12 3e-6\n",
            );
        }
        let engine = Engine::new(config(tmp.path())).unwrap();
        Self { tmp, engine }
    }

    fn path(&self, path: &str) -> String {
        self.tmp.path().join(path).to_string_lossy().into_owned()
    }

    fn analysis(&self) -> AnalysisForm {
        AnalysisForm {
            input_dir: self.path("data/in"),
            extension: ".txt".into(),
            ..AnalysisForm::default()
        }
    }

    async fn finish(&self, id: &str) -> RunRecord {
        for _ in 0..500 {
            let record = self.engine.record(id).unwrap();
            if record.status != RunStatus::Running {
                return record;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the run did not end");
    }

    async fn run(&self, job: Job) -> RunRecord {
        let id = self.engine.start(job).unwrap();
        self.finish(&id).await
    }
}

fn problem(err: EngineError) -> String {
    match err {
        EngineError::Invalid(problems) => problems[0].field.clone(),
        other => panic!("{other}"),
    }
}

#[tokio::test]
async fn an_analysis_from_start_to_plots() {
    let bench = Bench::new(
        r#"grep -q 'InputDirectory' ../etc/configuration.cfg || exit 3
           echo out; echo err >&2
           printf '0 0.5\n1e-12 0.7\n' > ../data/a.txt
           touch ../plots/hist_convol_functor.pdf"#,
    );
    let record = bench.run(Job::Analysis(bench.analysis())).await;
    assert_eq!(record.status, RunStatus::Completed, "{record:?}");
    assert_eq!(record.total, Some(3));

    let view = bench.engine.view(&record.id).unwrap();
    assert!(view.log.contains(&"out".to_owned()) && view.log.contains(&"err".to_owned()));
    assert_eq!(view.signals, 1);
    assert_eq!(view.folder, format!("~/data/results/{}", record.id));
    assert_eq!(
        view.files,
        [
            "etc/configuration.cfg",
            "log.txt",
            "plots/hist_convol_functor.pdf"
        ]
    );
    assert!(view.config.contains("InputDirectory"));

    let wave = bench.engine.waveform(&record.id, 0).unwrap();
    assert_eq!(wave.panels.len(), 2);
    assert_eq!(wave.panels[1].series[0].points, [(0.0, 0.5), (1e-12, 0.7)]);
    assert!(bench.engine.measurements(&record.id).unwrap().is_empty());
    assert_eq!(bench.engine.list().len(), 1);
}

#[tokio::test]
async fn an_error_with_exit_status_zero_is_a_failure() {
    let bench = Bench::new("echo '[EXIT:] No input files'; exit 0");
    let record = bench.run(Job::Analysis(bench.analysis())).await;
    assert_eq!(record.status, RunStatus::Failed);
    assert!(record.message.unwrap().contains("No input files"));
}

#[tokio::test]
async fn crashes_and_exceptions_are_explained() {
    let bench = Bench::new("kill -SEGV $$");
    let record = bench.run(Job::Analysis(bench.analysis())).await;
    assert_eq!(record.status, RunStatus::Failed);
    assert!(record.message.unwrap().contains("signal 11"));

    let bench = Bench::new("echo '  what():  SettingTypeException' >&2; kill -ABRT $$");
    let record = bench.run(Job::Analysis(bench.analysis())).await;
    assert!(record.message.unwrap().ends_with("SettingTypeException"));
}

#[tokio::test]
async fn one_run_at_a_time_and_cancel() {
    let bench = Bench::new("exec sleep 30");
    let id = bench.engine.start(Job::Analysis(bench.analysis())).unwrap();
    let second = bench.engine.start(Job::Analysis(bench.analysis()));
    assert!(matches!(second, Err(EngineError::Refused(_))));
    assert_eq!(bench.engine.list()[0].status, RunStatus::Running);
    bench.engine.cancel(&id).unwrap();
    assert_eq!(bench.finish(&id).await.status, RunStatus::Cancelled);
    // The next run may start as soon as the last one is out of the way.
    for _ in 0..100 {
        if bench.engine.cancel(&id).is_err() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let next = bench.engine.start(Job::Analysis(bench.analysis())).unwrap();
    bench.engine.cancel(&next).unwrap();
    assert_eq!(bench.finish(&next).await.status, RunStatus::Cancelled);
}

#[tokio::test]
async fn problems_are_found_before_starting() {
    let bench = Bench::new("exit 9");
    let start = |form: AnalysisForm| problem(bench.engine.start(Job::Analysis(form)).unwrap_err());
    let form = || bench.analysis();
    write(&bench.tmp.path().join("data/noise/n1.txt"), "1\n");
    write(&bench.tmp.path().join("data/tabs.txt"), "0\t1\n1\t2\n");

    assert_eq!(
        start(AnalysisForm {
            extension: ".csv".into(),
            ..form()
        }),
        "extension"
    );
    assert_eq!(
        start(AnalysisForm {
            column: "7".into(),
            ..form()
        }),
        "input_dir"
    );
    assert_eq!(
        start(AnalysisForm {
            input_dir: bench.path("data/none"),
            ..form()
        }),
        "input_dir"
    );
    assert_eq!(
        start(AnalysisForm {
            input_dir: "/etc".into(),
            ..form()
        }),
        "input_dir"
    );
    let noise = AnalysisForm {
        noise: Noise::Files,
        noise_dir: bench.path("data/noise"),
        ..form()
    };
    assert_eq!(start(noise), "noise_dir");
    let mut tf = AnalysisForm {
        tf_file: bench.path("data/tabs.txt"),
        ..form()
    };
    tf.readout = Readout::FromFile;
    assert_eq!(start(tf), "tf_file");
    // A refused run leaves nothing behind.
    assert_eq!(
        std::fs::read_dir(bench.path("data/results"))
            .unwrap()
            .count(),
        0
    );
}

#[tokio::test]
async fn the_other_programs_end_in_the_same_layout() {
    // Each program leaves its files where the real one does.
    let bench = Bench::new(
        r#"case "$0" in
             *deconvolution*) echo '0 1' > ../tf.txt ;;
             *resampling*) mkdir ../input/Resampled; for f in ../input/*.txt; do cp "$f" ../input/Resampled/; done ;;
             *) mkdir -p 3Ddiamond/H3D_Currents/data_NOT_arbitrary 3Ddiamond/H3D_TF
                echo '0 1' > 3Ddiamond/H3D_Currents/data_NOT_arbitrary/x.txt; echo '0 1' > 3Ddiamond/H3D_TF/t.txt ;;
           esac"#,
    );
    let deconvolution = DeconvolutionForm {
        input_file: bench.path("data/in/a.txt"),
        output_file: bench.path("data/in/b.txt"),
        name: "tf".into(),
        ..DeconvolutionForm::default()
    };
    let resampling = ResamplingForm {
        source: bench.path("data/in"),
        extension: ".txt".into(),
        ..ResamplingForm::default()
    };
    let mut diamond = DiamondForm {
        input_dir: bench.path("data/diamond"),
        ..DiamondForm::default()
    };
    diamond.tracks = Tracks::Parallel;
    for name in diamond.expected_files() {
        write(
            &bench.tmp.path().join("data/diamond").join(name),
            &"0 1 2 3 4 5 6 7 8 9\n".repeat(3),
        );
    }
    for (job, signals, folders) in [
        (Job::Deconvolution(deconvolution), 1, vec!["data", "etc"]),
        (Job::Resampling(resampling), 3, vec!["data", "etc"]),
        (
            Job::Diamond(diamond),
            1,
            vec!["data", "etc", "transfer_functions"],
        ),
    ] {
        let record = bench.run(job).await;
        assert_eq!(record.status, RunStatus::Completed, "{record:?}");
        assert_eq!(bench.engine.view(&record.id).unwrap().signals, signals);
        assert!(
            !bench
                .engine
                .waveform(&record.id, 0)
                .unwrap()
                .panels
                .is_empty()
        );
        let dir = PathBuf::from(bench.path("data/results")).join(&record.id);
        let mut found: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        found.sort();
        assert_eq!(found, folders);
        // The user's own files are only ever linked.
        assert!(!Path::new(&bench.path("data/in/Resampled")).exists());
        while bench.engine.cancel(&record.id).is_ok() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
}

#[tokio::test]
async fn a_program_that_leaves_no_results_has_failed() {
    let bench = Bench::new("exit 0");
    let form = ResamplingForm {
        source: bench.path("data/in"),
        extension: ".txt".into(),
        ..ResamplingForm::default()
    };
    let record = bench.run(Job::Resampling(form)).await;
    assert_eq!(record.status, RunStatus::Failed);
}

#[tokio::test]
async fn files_and_ids_stay_inside_the_run() {
    let bench = Bench::new("exit 0");
    let id = bench.run(Job::Analysis(bench.analysis())).await.id;
    assert!(bench.engine.file(&id, "etc/configuration.cfg").is_ok());
    for bad in ["../../in/a.txt", "/etc/passwd", "etc", "nope"] {
        assert!(
            matches!(bench.engine.file(&id, bad), Err(EngineError::NotFound)),
            "{bad}"
        );
    }
    for bad in ["", "..", "../in", "x/y"] {
        assert!(
            matches!(bench.engine.record(bad), Err(EngineError::NotFound)),
            "{bad}"
        );
    }
}

#[tokio::test]
async fn runs_of_a_dead_server_are_marked() {
    let bench = Bench::new("exec sleep 30");
    let id = bench.engine.start(Job::Analysis(bench.analysis())).unwrap();
    let next = Engine::new(config(bench.tmp.path())).unwrap();
    assert_eq!(next.record(&id).unwrap().status, RunStatus::Interrupted);
    bench.engine.cancel(&id).unwrap();
    bench.finish(&id).await;
}

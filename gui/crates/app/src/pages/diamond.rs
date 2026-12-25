//! The resistive columns of a 3D diamond detector.

use domain::Job;
use domain::analysis::Separator;
use domain::number::parse_float;
use domain::tools::Tracks;
use leptos::prelude::*;
use leptos_meta::Title;

use crate::fields::{PathField, Pick, SelectField, TextField, bind};
use crate::forms::{Check, Forms};
use crate::preview::{SignalPreview, Source};
use crate::run_panel::RunPanel;

#[component]
pub fn DiamondPage() -> impl IntoView {
    let form = expect_context::<Forms>().diamond;
    let job = Signal::derive(move || Job::Diamond(form.get()));
    Check::provide(job);
    let arbitrary = Memo::new(move |_| form.with(|f| f.tracks == Tracks::Arbitrary));
    let source = Signal::derive(move || {
        form.with(|f| Source {
            path: f.input_dir.clone(),
            // The first depth step of every track, or the tracks themselves.
            extension: if f.tracks == Tracks::Arbitrary {
                "_z01.txt"
            } else {
                ".txt"
            }
            .to_owned(),
            separator: Separator::Whitespace,
            skip_lines: f.skip_lines.clone(),
            column: "1".to_owned(),
        })
    });
    // Which files the program will look for, spelled out.
    let files = move || {
        form.with(|f| {
            let prefix = f.prefix.trim();
            let (tracks, steps) = (f.track_count.trim(), f.steps.trim());
            match f.tracks {
                Tracks::Arbitrary => format!(
                    "The folder needs {prefix}1_z01.txt, and so on, for every track up to {tracks} and every depth step up to {steps}."
                ),
                Tracks::Parallel => format!("The folder needs {prefix}1.txt to {prefix}{tracks}.txt."),
            }
        })
    };
    let columns = move || {
        form.with(|f| {
            if arbitrary.get() || parse_float(&f.rn) != parse_float(&f.rp) {
                "Columns: time, total current, electron current, hole current."
            } else {
                "Columns: time and total current."
            }
        })
    };
    view! {
        <Title text="3D diamond" />
        <h1>"3D diamond"</h1>
        <p class="lead">
            "Applies the resistive columns of an ideal 3D diamond detector to a set of currents. The analysis can use the results as input signals."
        </p>
        <div class="workspace">
            <form on:submit=|ev| ev.prevent_default()>
                <section class="card">
                    <h2>"Currents"</h2>
                    <div class="fields">
                        <PathField bind=bind!(form, input_dir) label="Folder" pick=Pick::Folder />
                        <SelectField
                            bind=bind!(form, tracks)
                            label="Tracks"
                            options=vec![(Tracks::Arbitrary, "In any direction"), (Tracks::Parallel, "Parallel to the columns")]
                        />
                        <TextField bind=bind!(form, prefix) label="File names start with" />
                        <TextField bind=bind!(form, track_count) label="Number of tracks" />
                        <TextField bind=bind!(form, skip_lines) label="Lines to skip" hint="At the top of every file." />
                    </div>
                    <p class="muted">{files}" "{columns}</p>
                </section>
                <section class="card">
                    <h2>"Detector"</h2>
                    <div class="fields">
                        <TextField bind=bind!(form, rn) label="Negative column resistance" unit="Ω" />
                        <TextField bind=bind!(form, rp) label="Positive column resistance" unit="Ω" />
                        <TextField bind=bind!(form, cd) label="Detector capacitance" unit="F" />
                        <TextField bind=bind!(form, steps) label="Depth steps" />
                    </div>
                    <Show when=move || arbitrary.get()>
                        <PathField
                            bind=bind!(form, zin_file)
                            label="Input impedance"
                            pick=Pick::File
                            hint="The pulse response of the readout's input impedance: time and value. The examples have some in Zin_Files."
                        />
                    </Show>
                </section>
                <section class="card">
                    <h2>"Sampling"</h2>
                    <div class="fields">
                        <TextField bind=bind!(form, dt) label="Time step, dT" unit="s" hint="The step of the currents." />
                        <TextField bind=bind!(form, samples) label="Samples" />
                    </div>
                </section>
            </form>
            <aside>
                <SignalPreview
                    title="Input preview"
                    source
                    y=Signal::stored(("Current", "A"))
                    skip=bind!(form, skip_lines)
                    dt=bind!(form, dt)
                />
                <RunPanel job />
            </aside>
        </div>
    }
}

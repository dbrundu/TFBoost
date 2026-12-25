//! The main program: convolution, noise, digitization and measurements.

use domain::Job;
use domain::analysis::{Noise, effective_samples};
use domain::circuit::{Readout, derived};
use domain::number::{parse_float, parse_int};
use leptos::prelude::*;
use leptos_meta::Title;

use super::separators;
use crate::fields::{Bind, PathField, Pick, SelectField, TextField, Toggle, bind};
use crate::forms::{Check, Forms};
use crate::preview::{SignalPreview, Source};
use crate::run_panel::RunPanel;

#[component]
pub fn AnalysisPage() -> impl IntoView {
    let form = expect_context::<Forms>().analysis;
    let job = Signal::derive(move || Job::Analysis(form.get()));
    Check::provide(job);

    let readout = Memo::new(move |_| form.with(|f| f.readout));
    let source = Signal::derive(move || {
        form.with(|f| Source {
            path: f.input_dir.clone(),
            extension: f.extension.clone(),
            separator: f.separator,
            skip_lines: f.skip_lines.clone(),
            column: f.column.clone(),
        })
    });
    let y = Signal::derive(move || {
        if readout.get() == Readout::None {
            ("Voltage", "V")
        } else {
            ("Current", "A")
        }
    });

    view! {
        <Title text="Analysis" />
        <h1>"Analysis"</h1>
        <p class="lead">
            "Convolves input signals with the response of a readout, adds noise and digitization, and measures timing and amplitude."
        </p>
        <div class="workspace">
            <form on:submit=|ev| ev.prevent_default()>
                <Input />
                <ReadoutSection />
                <NoiseSection />
                <Digitization />
                <Measurements />
                <More />
            </form>
            <aside>
                <SignalPreview title="Input preview" source y skip=bind!(form, skip_lines) dt=bind!(form, dt) />
                <RunPanel job />
            </aside>
        </div>
    }
}

#[component]
fn Input() -> impl IntoView {
    let form = expect_context::<Forms>().analysis;
    let extension = bind!(form, extension);
    view! {
        <section class="card">
            <h2>"Input signals"</h2>
            <div class="fields">
                <PathField
                    bind=bind!(form, input_dir)
                    label="Folder"
                    pick=Pick::Folder
                    hint="One file per event, with time and current in columns."
                    on_folder=extension.set
                />
                <TextField bind=extension label="Files ending with" />
                <SelectField bind=bind!(form, separator) label="Columns separated by" options=separators() />
                <TextField bind=bind!(form, column) label="Signal column" hint="Counted from 0; the time is 0." />
                <TextField bind=bind!(form, skip_lines) label="Lines to skip" hint="At the top of every file." />
                <TextField bind=bind!(form, max_files) label="Events at most" hint="Files are taken in no particular order." />
                <TextField bind=bind!(form, scale) label="Multiply by" hint="Use -1 for negative signals." />
            </div>
            <Toggle bind=bind!(form, same_curve) label="Use the same file for every event" />
            <Show when=move || form.with(|f| f.same_curve)>
                <div class="fields">
                    <TextField bind=bind!(form, same_curve_file) label="File name" hint="In the folder above." />
                </div>
            </Show>
        </section>
    }
}

#[component]
fn ReadoutSection() -> impl IntoView {
    let form = expect_context::<Forms>().analysis;
    let readout = Memo::new(move |_| form.with(|f| f.readout));
    let choice = Bind {
        name: "readout",
        get: readout.into(),
        set: Callback::new(move |value| form.update(|f| f.set_readout(value))),
    };
    let circuit = move || {
        let params = readout.get().params();
        let fields = params
            .iter()
            .map(|p| {
                let bind = Bind {
                    name: p.key,
                    get: Signal::derive(move || {
                        form.with(|f| f.param(p.key).unwrap_or_default().to_owned())
                    }),
                    set: Callback::new(move |value| {
                        form.update(|f| drop(f.params.insert(p.key.to_owned(), value)))
                    }),
                };
                view! { <TextField bind label=p.label unit=p.unit symbol=Some(p.symbol) /> }
            })
            .collect_view();
        let diagram = readout.get().diagram().map(|file| {
            view! { <img class="diagram" src=format!("/img/{file}") alt=format!("Circuit of the {}", readout.get().label()) /> }
        });
        (!params.is_empty()).then(|| view! { {diagram} <div class="fields">{fields}</div> })
    };
    let results = move || {
        let rows = form.with(|f| derived(f.readout, |key| f.param(key).and_then(parse_float)));
        (!rows.is_empty()).then(|| {
            let rows = rows
                .into_iter()
                .map(|row| view! { <div><dt>{row.label}</dt><dd>{row.value}</dd></div> })
                .collect_view();
            view! { <dl class="results">{rows}</dl> }
        })
    };
    let samples_used = move || {
        let asked = form.with(|f| parse_int(&f.samples))?;
        let used = effective_samples(asked);
        (used != asked && used > 0)
            .then(|| view! { <p class="advice">{format!("The program rounds {asked} samples up to {used}, a power of two.")}</p> })
    };
    view! {
        <section class="card">
            <h2>"Readout"</h2>
            <SelectField bind=choice label="Transfer function" options=Readout::ALL.iter().map(|r| (*r, r.label())).collect() />
            <p class="muted">{move || readout.get().description()}</p>
            {circuit}
            {results}
            <Show when=move || readout.get() == Readout::FromFile>
                <div class="fields">
                    <PathField bind=bind!(form, tf_file) label="Transfer function file" pick=Pick::File />
                    <TextField bind=bind!(form, tf_skip_lines) label="Lines to skip in it" />
                </div>
            </Show>
            <h3>"Sampling"</h3>
            <div class="fields">
                <TextField bind=bind!(form, dt) label="Time step, dT" unit="s" hint="The step of the input signals." />
                <TextField bind=bind!(form, samples) label="Samples" hint="Rounded up to a power of two." />
                <TextField bind=bind!(form, offset) label="Empty samples before the signal" />
            </div>
            {samples_used}
        </section>
    }
}

#[component]
fn NoiseSection() -> impl IntoView {
    let form = expect_context::<Forms>().analysis;
    let noise = Memo::new(move |_| form.with(|f| f.noise));
    let no_baseline =
        move || noise.get() != Noise::None && form.with(|f| parse_int(&f.offset)) == Some(0);
    view! {
        <section class="card">
            <h2>"Noise"</h2>
            <SelectField
                bind=bind!(form, noise)
                label="Electronic noise"
                options=Noise::ALL.iter().map(|n| (*n, n.label())).collect()
            />
            <Show when=move || matches!(noise.get(), Noise::White | Noise::Red)>
                <div class="fields">
                    <TextField bind=bind!(form, noise_sigma) label="RMS" unit="V" />
                    <Show when=move || noise.get() == Noise::Red>
                        <TextField
                            bind=bind!(form, noise_correlation)
                            label="Correlation"
                            hint="Between neighbouring samples, from 0 to 1."
                        />
                    </Show>
                </div>
            </Show>
            <Show when=move || noise.get() == Noise::Files>
                <PathField
                    bind=bind!(form, noise_dir)
                    label="Folder with the noise"
                    pick=Pick::Folder
                    hint="One file per event, one value in mV per line."
                />
            </Show>
            <Show when=no_baseline>
                <p class="advice">
                    "The noise RMS is measured before the signal starts. Leave some empty samples there to get it."
                    <button type="button" on:click=move |_| form.update(|f| f.offset = "1000".to_owned())>"Use 1000"</button>
                </p>
            </Show>
        </section>
    }
}

#[component]
fn Digitization() -> impl IntoView {
    let form = expect_context::<Forms>().analysis;
    view! {
        <section class="card">
            <h2>"Digitization"</h2>
            <Toggle bind=bind!(form, time_digitization) label="Sample the output in time" />
            <Show when=move || form.with(|f| f.time_digitization)>
                <div class="fields">
                    <TextField bind=bind!(form, sampling_dt) label="Sampling step" unit="s" />
                    <Toggle bind=bind!(form, random_phase) label="Random phase" hint="Each event starts at a random point of the step." />
                </div>
            </Show>
            <Toggle bind=bind!(form, voltage_digitization) label="Round the voltage like an ADC" />
            <Show when=move || form.with(|f| f.voltage_digitization)>
                <div class="fields">
                    <TextField bind=bind!(form, adc_max) label="Full scale" unit="V" hint="Sets the step size. Higher voltages are not clipped." />
                    <TextField bind=bind!(form, adc_bits) label="Bits" />
                </div>
            </Show>
        </section>
    }
}

#[component]
fn Measurements() -> impl IntoView {
    let form = expect_context::<Forms>().analysis;
    view! {
        <section class="card">
            <h2>"Measurements"</h2>
            <div class="fields">
                <TextField bind=bind!(form, le_threshold) label="Leading-edge threshold" unit="V" />
                <TextField bind=bind!(form, cfd_fraction) label="CFD fraction" hint="Of the peak, from 0 to 1." />
                <TextField bind=bind!(form, arc_delay) label="ARC delay" unit="s" hint="Amplitude- and rise-time-compensated." />
                <TextField bind=bind!(form, fit_half_width) label="Fit half-width" hint="Samples on each side of a crossing." />
                <TextField bind=bind!(form, reject_clean) label="Skip events below" unit="V" hint="Peak without noise." />
                <TextField bind=bind!(form, reject_noisy) label="Skip noisy events below" unit="V" hint="Peak with noise." />
            </div>
            <Toggle bind=bind!(form, linear_fit) label="Fit a line around each threshold crossing" />
            <Toggle bind=bind!(form, gaussian_fit) label="Fit a Gaussian around the peak" />
        </section>
    }
}

/// Settings most runs leave alone.
#[component]
fn More() -> impl IntoView {
    let form = expect_context::<Forms>().analysis;
    view! {
        <details class="card">
            <summary><h2>"More settings"</h2></summary>
            <Toggle bind=bind!(form, time_reference) label="Smear the arrival times with the resolution of a time reference" />
            <Show when=move || form.with(|f| f.time_reference)>
                <div class="fields">
                    <TextField bind=bind!(form, time_reference_sigma) label="Resolution" unit="s" />
                </div>
            </Show>
            <Toggle bind=bind!(form, low_pass) label="Low-pass filter the output" />
            <Show when=move || form.with(|f| f.low_pass)>
                <div class="fields">
                    <TextField bind=bind!(form, low_pass_frequency) label="Cut-off frequency" unit="Hz" />
                    <TextField bind=bind!(form, low_pass_order) label="Order" />
                    <Toggle bind=bind!(form, low_pass_noise_only) label="Filter only the noise" />
                </div>
            </Show>
            <Toggle bind=bind!(form, save_waveforms) label="Save every output signal" hint="Needed to look at the signals afterwards." />
            <div class="fields">
                <TextField bind=bind!(form, histogram_bins) label="Histogram bins" />
            </div>
        </details>
    }
}

//! From a measured input and output to the transfer function.

use domain::Job;
use leptos::prelude::*;
use leptos_meta::Title;

use super::separators;
use crate::fields::{PathField, Pick, SelectField, TextField, Toggle, bind};
use crate::forms::{Check, Forms};
use crate::preview::{SignalPreview, Source};
use crate::run_panel::RunPanel;

#[component]
pub fn DeconvolutionPage() -> impl IntoView {
    let form = expect_context::<Forms>().deconvolution;
    let job = Signal::derive(move || Job::Deconvolution(form.get()));
    Check::provide(job);
    let input = Signal::derive(move || {
        form.with(|f| Source {
            path: f.input_file.clone(),
            extension: String::new(),
            separator: f.input_separator,
            skip_lines: f.input_skip.clone(),
            column: "1".to_owned(),
        })
    });
    let output = Signal::derive(move || {
        form.with(|f| Source {
            path: f.output_file.clone(),
            extension: String::new(),
            separator: f.output_separator,
            skip_lines: f.output_skip.clone(),
            column: "1".to_owned(),
        })
    });
    view! {
        <Title text="Deconvolution" />
        <h1>"Deconvolution"</h1>
        <p class="lead">
            "Finds the transfer function that turns a known input into a measured output. The analysis can use the result as its readout."
        </p>
        <div class="workspace">
            <form on:submit=|ev| ev.prevent_default()>
                <section class="card">
                    <h2>"Input signal"</h2>
                    <div class="fields">
                        <PathField bind=bind!(form, input_file) label="Input file" pick=Pick::File hint="Two columns: time and current." />
                        <SelectField bind=bind!(form, input_separator) label="Columns separated by" options=separators() />
                        <TextField bind=bind!(form, input_skip) label="Lines to skip" />
                    </div>
                </section>
                <section class="card">
                    <h2>"Output signal"</h2>
                    <div class="fields">
                        <PathField bind=bind!(form, output_file) label="Output file" pick=Pick::File hint="Two columns: time and voltage." />
                        <SelectField bind=bind!(form, output_separator) label="Columns separated by" options=separators() />
                        <TextField bind=bind!(form, output_skip) label="Lines to skip" />
                        <TextField bind=bind!(form, scale) label="Multiply by" hint="The transfer function is scaled with it." />
                    </div>
                </section>
                <section class="card">
                    <h2>"Transfer function"</h2>
                    <div class="fields">
                        <TextField bind=bind!(form, dt) label="Time step, dT" unit="s" hint="Both signals are resampled to it." />
                        <TextField bind=bind!(form, samples) label="Samples" />
                        <TextField bind=bind!(form, name) label="Name" hint="Of the file with the result." />
                    </div>
                    <Toggle bind=bind!(form, filter) label="Low-pass filter the output first" hint="Noise at high frequencies grows in a deconvolution." />
                    <Show when=move || form.with(|f| f.filter)>
                        <div class="fields">
                            <TextField bind=bind!(form, filter_frequency) label="Cut-off frequency" unit="Hz" />
                            <TextField bind=bind!(form, filter_order) label="Order" />
                        </div>
                    </Show>
                </section>
            </form>
            <aside>
                <SignalPreview title="Input preview" source=input y=Signal::stored(("Current", "A")) skip=bind!(form, input_skip) />
                <SignalPreview title="Output preview" source=output y=Signal::stored(("Voltage", "V")) skip=bind!(form, output_skip) />
                <RunPanel job />
            </aside>
        </div>
    }
}

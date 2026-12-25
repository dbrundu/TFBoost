//! Signals on a new, uniform time step.

use domain::Job;
use leptos::prelude::*;
use leptos_meta::Title;

use super::separators;
use crate::fields::{PathField, Pick, SelectField, TextField, bind};
use crate::forms::{Check, Forms};
use crate::preview::{SignalPreview, Source};
use crate::run_panel::RunPanel;

#[component]
pub fn ResamplingPage() -> impl IntoView {
    let form = expect_context::<Forms>().resampling;
    let job = Signal::derive(move || Job::Resampling(form.get()));
    Check::provide(job);
    let source = Signal::derive(move || {
        form.with(|f| Source {
            path: f.source.clone(),
            extension: f.extension.clone(),
            separator: f.separator,
            skip_lines: f.skip_lines.clone(),
            column: "1".to_owned(),
        })
    });
    let extension = bind!(form, extension);
    view! {
        <Title text="Resampling" />
        <h1>"Resampling"</h1>
        <p class="lead">
            "Puts signals on a uniform time step, as the analysis needs them. The original files stay as they are."
        </p>
        <div class="workspace">
            <form on:submit=|ev| ev.prevent_default()>
                <section class="card">
                    <h2>"Signals"</h2>
                    <div class="fields">
                        <PathField
                            bind=bind!(form, source)
                            label="File or folder"
                            pick=Pick::Either
                            hint="Two columns: time and value."
                            on_folder=extension.set
                        />
                        <TextField bind=extension label="Files ending with" />
                        <SelectField bind=bind!(form, separator) label="Columns separated by" options=separators() />
                        <TextField bind=bind!(form, skip_lines) label="Lines to skip" hint="At the top of every file." />
                    </div>
                </section>
                <section class="card">
                    <h2>"New sampling"</h2>
                    <div class="fields">
                        <TextField bind=bind!(form, dt) label="Time step, dT" unit="s" />
                        <TextField bind=bind!(form, samples) label="Samples" />
                        <TextField bind=bind!(form, scale) label="Multiply by" hint="Use -1 for negative signals." />
                    </div>
                </section>
            </form>
            <aside>
                <SignalPreview title="Preview" source y=Signal::stored(("Value", "")) skip=bind!(form, skip_lines) />
                <RunPanel job />
            </aside>
        </div>
    }
}

//! One run: its progress while it lasts, then its results.

use std::time::Duration;

use domain::Job;
use domain::views::{HistogramGroup, Measurement, RunRecord, RunStatus, RunView};
use leptos::html::Pre;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_meta::Title;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map};

use super::runs::{LocalTime, StatusBadge, duration};
use crate::api;
use crate::chart::{BarPlot, LinePlot, Quantity};
use crate::error::ApiError;
use crate::forms::Forms;
use crate::preview::Pager;
use crate::run_panel::{ConfigFile, url_encoded};

#[component]
pub fn RunPage() -> impl IntoView {
    let params = use_params_map();
    let id = Memo::new(move |_| params.with(|p| p.get("id").unwrap_or_default()));
    let run = Resource::new(move || id.get(), api::get_run);
    view! {
        <Title text="Run" />
        <Suspense fallback=|| view! { <p class="empty">"Loading…"</p> }>
            {move || Suspend::new(async move {
                match run.await {
                    Ok(view) => view! { <Detail initial=view /> }.into_any(),
                    Err(err) => view! {
                        <h1>"Run"</h1>
                        <p class="problem">{err.to_string()}</p>
                        <p><A href="/runs">"All runs"</A></p>
                    }.into_any(),
                }
            })}
        </Suspense>
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Signals,
    Measurements,
    Configuration,
    Log,
}

impl Tab {
    fn label(self) -> &'static str {
        match self {
            Self::Signals => "Signals",
            Self::Measurements => "Measurements",
            Self::Configuration => "Configuration",
            Self::Log => "Log",
        }
    }
}

#[component]
fn Detail(initial: RunView) -> impl IntoView {
    let id = StoredValue::new(initial.record.id.clone());
    let job = StoredValue::new(initial.record.job.clone());
    let started = initial.record.started_ms;
    let title = initial.record.job.title();
    let subject = initial.record.job.subject().to_owned();
    let config_name = initial.record.job.config_name();
    let config = initial.config.clone();
    let folder = initial.folder.clone();
    let is_analysis = matches!(initial.record.job, Job::Analysis(_));

    let run = RwSignal::new(initial);
    let status = Memo::new(move |_| run.with(|r| r.record.status));
    let running = Memo::new(move |_| status.get() == RunStatus::Running);
    let signals = Memo::new(move |_| run.with(|r| r.signals));
    let lost = RwSignal::new(false);

    let asking = StoredValue::new(false);
    let refresh = move || {
        if asking.try_get_value() != Some(false) {
            return;
        }
        asking.set_value(true);
        spawn_local(async move {
            let answer = api::get_run(id.get_value()).await;
            // The page may have been left in the meantime.
            if asking.try_get_value().is_none() {
                return;
            }
            asking.set_value(false);
            lost.set(answer.is_err());
            if let Ok(view) = answer {
                run.set(view);
            }
        });
    };
    Effect::new(move |_| {
        if !running.get() {
            return;
        }
        if let Ok(timer) = set_interval_with_handle(refresh, Duration::from_secs(1)) {
            on_cleanup(move || timer.clear());
        }
    });

    let refused = RwSignal::new(None::<ApiError>);
    let cancel = move |_| {
        spawn_local(async move {
            let answer = api::cancel_run(id.get_value()).await;
            refused.try_set(answer.err());
        });
    };
    let forms = expect_context::<Forms>();
    let navigate = use_navigate();
    let edit = move |_| {
        let job = job.get_value();
        let page = job.page();
        forms.load(job);
        navigate(page, Default::default());
    };

    // Until the user picks a tab: the log while running and after a failure,
    // then the results.
    let picked = RwSignal::new(None::<Tab>);
    let tab = Memo::new(move |_| {
        picked.get().unwrap_or(match status.get() {
            RunStatus::Completed if is_analysis => Tab::Measurements,
            RunStatus::Completed if signals.get() > 0 => Tab::Signals,
            _ => Tab::Log,
        })
    });
    let tabs = [
        Tab::Measurements,
        Tab::Signals,
        Tab::Configuration,
        Tab::Log,
    ]
    .into_iter()
    .filter(|t| *t != Tab::Measurements || is_analysis)
    .map(|t| {
        view! {
            <button
                type="button"
                role="tab"
                id=format!("tab-{}", t.label())
                aria-controls="tab-panel"
                aria-selected=move || (tab.get() == t).to_string()
                on:click=move |_| picked.set(Some(t))
            >
                {t.label()}
            </button>
        }
    })
    .collect_view();
    let config = StoredValue::new(config);
    let panel = move || {
        match tab.get() {
        Tab::Signals => match (running.get(), signals.get()) {
            (true, _) => view! { <p class="empty">"The signals appear here when the run ends."</p> }.into_any(),
            (_, 0) => view! { <p class="empty">"This run saved no signals."</p> }.into_any(),
            _ => view! { <Signals id=id.get_value() /> }.into_any(),
        },
        Tab::Measurements if running.get() => {
            view! { <p class="empty">"The measurements appear here when the run ends."</p> }.into_any()
        }
        Tab::Measurements => view! { <Measurements id=id.get_value() /> }.into_any(),
        Tab::Configuration => view! { <div class="card"><ConfigFile name=config_name text=config.get_value() /></div> }.into_any(),
        Tab::Log => view! { <Log run /> }.into_any(),
    }
    };

    view! {
        <div class="heading">
            <h1>{title}</h1>
            <StatusBadge status=status />
            <span class="spacer"></span>
            <Show when=move || running.get()>
                <button type="button" on:click=cancel>"Cancel"</button>
            </Show>
            <button type="button" on:click=edit>"Edit settings and run again"</button>
        </div>
        <p class="muted">
            <span class="path">{subject}</span>" · "<LocalTime ms=started />
            {move || run.with(|r| r.record.finished_ms).map(|end| format!(" · took {}", duration(end - started)))}
        </p>
        <div aria-live="polite">
            {move || run.with(|r| state(&r.record))}
            {move || refused.get().map(|err| view! { <p class="problem">{err.to_string()}</p> })}
            {move || lost.get().then(|| view! { <p class="problem">{ApiError::Unreachable.to_string()}</p> })}
        </div>
        <div class="tabs" role="tablist" aria-label="Results">{tabs}</div>
        <div id="tab-panel" role="tabpanel" aria-labelledby=move || format!("tab-{}", tab.get().label())>{panel}</div>
        <Files run id=id.get_value() />
        <p class="muted">"Everything is saved in "<code>{folder}</code></p>
    }
}

/// What happened, in words.
fn state(record: &RunRecord) -> impl IntoView + use<> {
    let scan = &record.scan;
    let progress = (record.status == RunStatus::Running).then(|| {
        let done = scan.started.saturating_sub(1);
        match record.total {
            Some(total) if scan.started > 0 => view! {
                <p class="progress">
                    <progress max=total.to_string() value=done.to_string()></progress>
                    {format!("File {} of {total}", scan.started.min(total))}
                </p>
            }
            .into_any(),
            _ => view! { <p class="progress"><progress></progress>"Working…"</p> }.into_any(),
        }
    });
    let message = record
        .message
        .clone()
        .map(|m| view! { <p class="problem">{m}</p> });
    let skipped = (scan.skipped > 0 && record.status != RunStatus::Running).then(|| {
        let text = match (scan.skipped, record.total) {
            (n, Some(total)) => {
                format!("{n} of {total} events were skipped: their peak was below the limit.")
            }
            (n, None) => format!("{n} events were skipped: their peak was below the limit."),
        };
        view! { <p class="advice">{text}</p> }
    });
    let invalid = (scan.nan_warnings > 0).then(|| {
        view! {
            <p class="problem">
                "The program computed values that are not numbers (NaN), so these results can't be trusted. The log shows where."
            </p>
        }
    });
    view! { {progress} {message} {invalid} {skipped} }
}

#[component]
fn Files(run: RwSignal<RunView>, id: String) -> impl IntoView {
    let files = Memo::new(move |_| run.with(|r| r.files.clone()));
    let links = move || {
        files
            .get()
            .into_iter()
            .map(|file| {
                let name = file.rsplit('/').next().unwrap_or_default().to_owned();
                view! { <li><a href=format!("/runs/{id}/files/{}", url_encoded(&file)) target="_blank" rel="noopener">{name}</a></li> }
            })
            .collect_view()
    };
    view! { <ul class="files" aria-label="Files">{links}</ul> }
}

#[component]
fn Log(run: RwSignal<RunView>) -> impl IntoView {
    let element = NodeRef::<Pre>::new();
    let text = Memo::new(move |_| run.with(|r| r.log.join("\n")));
    // Follow the newest line.
    Effect::new(move |_| {
        text.track();
        if let Some(el) = element.get() {
            request_animation_frame(move || el.set_scroll_top(el.scroll_height()));
        }
    });
    view! {
        <pre class="code log" node_ref=element tabindex="0">
            {move || if text.with(String::is_empty) { "No output yet.".to_owned() } else { text.get() }}
        </pre>
    }
}

#[component]
fn Signals(id: String) -> impl IntoView {
    let index = RwSignal::new(0_usize);
    let id = StoredValue::new(id);
    let wave = Resource::new(
        move || index.get(),
        move |index| api::get_waveform(id.get_value(), index),
    );
    view! {
        <Transition fallback=|| view! { <p class="empty">"Loading…"</p> }>
            {move || Suspend::new(async move {
                match wave.await {
                    Err(err) => view! { <p class="problem">{err.to_string()}</p> }.into_any(),
                    Ok(wave) => {
                        let link = format!("/runs/{}/files/data/{}", id.get_value(), url_encoded(&wave.file));
                        let name = wave.file.clone();
                        view! {
                            <div class="card">
                                <p class="file"><code>{wave.file}</code><a href=link download=name>"Download"</a></p>
                                <Pager index at=wave.index count=wave.count />
                                {wave.panels.into_iter().map(|panel| view! { <LinePlot panel /> }).collect_view()}
                            </div>
                        }.into_any()
                    }
                }
            })}
        </Transition>
    }
}

#[component]
fn Measurements(id: String) -> impl IntoView {
    let id = StoredValue::new(id);
    let all = Resource::new(|| (), move |()| api::get_measurements(id.get_value()));
    view! {
        <Suspense fallback=|| view! { <p class="empty">"Loading…"</p> }>
            {move || Suspend::new(async move {
                match all.await {
                    Err(err) => view! { <p class="problem">{err.to_string()}</p> }.into_any(),
                    Ok(all) if all.is_empty() => view! { <p class="empty">"This run measured nothing."</p> }.into_any(),
                    Ok(all) => view! { <Distributions all /> }.into_any(),
                }
            })}
        </Suspense>
    }
}

/// The numbers in a table, and the histogram behind each.
#[component]
fn Distributions(all: Vec<Measurement>) -> impl IntoView {
    const GROUPS: [(HistogramGroup, &str); 3] = [
        (HistogramGroup::Clean, "Without noise"),
        (HistogramGroup::Noisy, "With noise"),
        (HistogramGroup::Jitter, "Jitter"),
    ];
    let present: Vec<_> = GROUPS
        .into_iter()
        .filter(|(g, _)| all.iter().any(|m| m.group == *g))
        .collect();
    let first = if present.iter().any(|(g, _)| *g == HistogramGroup::Noisy) {
        HistogramGroup::Noisy
    } else {
        HistogramGroup::Clean
    };
    let group = RwSignal::new(first);
    let choices = (present.len() > 1).then(|| {
        present
            .into_iter()
            .map(|(g, label)| {
                view! {
                    <button type="button" class="chip" aria-pressed=move || (group.get() == g).to_string() on:click=move |_| group.set(g)>
                        {label}
                    </button>
                }
            })
            .collect_view()
    });
    let all = StoredValue::new(all);
    let shown = move || {
        let group = group.get();
        all.with_value(|all| {
            all.iter()
                .filter(|m| m.group == group)
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    let rows = move || {
        shown()
            .into_iter()
            .map(|m| {
                let quantity = Quantity::of(&m.histogram.x_title);
                view! {
                    <tr>
                        <td>{m.title}</td>
                        <td class="number">{quantity.text(m.mean)}</td>
                        <td class="number">{quantity.text(m.sigma)}</td>
                        <td class="number">{m.histogram.entries.to_string()}</td>
                    </tr>
                }
            })
            .collect_view()
    };
    let plots = move || {
        shown()
            .into_iter()
            .map(|m| view! { <figure class="card"><figcaption><h3>{m.title.clone()}</h3></figcaption><BarPlot title=m.title histogram=m.histogram /></figure> })
            .collect_view()
    };
    view! {
        {choices.map(|c| view! { <div class="places" role="group" aria-label="Which measurements">{c}</div> })}
        <div class="card scroll">
            <table>
                <thead>
                    <tr><th>"Measurement"</th><th class="number">"Mean"</th><th class="number">"Standard deviation"</th><th class="number">"Events"</th></tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
        <div class="histograms">{plots}</div>
    }
}

//! A look at the chosen signals before running.

use std::time::Duration;

use domain::analysis::Separator;
use domain::number::{parse_float, parse_int, si};
use domain::views::{Panel, Preview, Series};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::chart::LinePlot;
use crate::error::ApiError;
use crate::fields::Bind;

/// Typing should not ask the server at every key.
const PAUSE: Duration = Duration::from_millis(300);

#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    /// A file, or a folder whose files end with `extension`.
    pub path: String,
    pub extension: String,
    pub separator: Separator,
    pub skip_lines: String,
    pub column: String,
}

fn whole(text: &str) -> usize {
    parse_int(text)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(0)
}

#[component]
pub fn SignalPreview(
    title: &'static str,
    source: Signal<Source>,
    /// Name and unit of the values.
    y: Signal<(&'static str, &'static str)>,
    skip: Bind<String>,
    /// The time step, for programs that trust it over the file's times.
    #[prop(optional)]
    dt: Option<Bind<String>>,
) -> impl IntoView {
    let source = Memo::new(move |_| source.get());
    let index = RwSignal::new(0_usize);
    let result = RwSignal::new(None::<Result<Preview, ApiError>>);
    // Only the answer to the latest question counts.
    let latest = StoredValue::new(0_u32);

    let folder = Memo::new(move |_| source.with(|s| s.path.clone()));
    Effect::new(move |_| {
        folder.track();
        index.set(0);
    });
    Effect::new(move |_| {
        let source = source.get();
        let index = index.get();
        latest.update_value(|n| *n += 1);
        let mine = latest.get_value();
        if source.path.trim().is_empty() {
            result.set(None);
            return;
        }
        set_timeout(
            move || {
                if latest.try_get_value() != Some(mine) {
                    return;
                }
                spawn_local(async move {
                    let (skip, column) = (whole(&source.skip_lines), whole(&source.column));
                    let answer = api::get_preview(
                        source.path,
                        source.extension,
                        source.separator,
                        skip,
                        column,
                        index,
                    )
                    .await;
                    if latest.try_get_value() == Some(mine) {
                        result.set(Some(answer));
                    }
                });
            },
            PAUSE,
        );
    });

    view! {
        <section class="card preview">
            <h2>{title}</h2>
            {move || match result.get() {
                None => view! { <p class="empty">"Choose the signals to see the first one here."</p> }.into_any(),
                Some(Err(err)) => view! { <p class="empty">{err.to_string()}</p> }.into_any(),
                Some(Ok(preview)) => view! { <Shown preview index y skip dt /> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn Shown(
    preview: Preview,
    index: RwSignal<usize>,
    y: Signal<(&'static str, &'static str)>,
    skip: Bind<String>,
    dt: Option<Bind<String>>,
) -> impl IntoView {
    let Preview {
        file,
        index: at,
        count,
        info,
        points,
    } = preview;
    let step = info.step.filter(|s| *s > 0.0 && info.uniform);
    // Signals here last nanoseconds: a step this long is only a count.
    let counts = step.is_some_and(|s| s > 1e-6);
    let facts = match step {
        _ if points.is_empty() => {
            "No numbers found. Check the separator and the column.".to_owned()
        }
        Some(_) if counts => {
            format!(
                "{} samples, numbered instead of timed, {} columns",
                info.samples, info.columns
            )
        }
        Some(step) => {
            format!(
                "{} samples, one every {}, {} columns",
                info.samples,
                si(step, "s"),
                info.columns
            )
        }
        _ => format!(
            "{} samples at uneven times, {} columns",
            info.samples, info.columns
        ),
    };
    let header = info.header_lines;
    let skip_header = (header > 0).then(|| {
        let text = match header {
            1 => "The first line has no numbers.".to_owned(),
            n => format!("The first {n} lines have no numbers."),
        };
        let lines = whole(&skip.get.get_untracked()) + header;
        view! {
            <p class="advice">
                {text}
                <button type="button" on:click=move |_| skip.set.run(lines.to_string())>{format!("Skip {lines}")}</button>
            </p>
        }
    });
    // Programs with a dT number the samples themselves and ignore the times.
    let use_step = dt.zip(step.filter(|_| !counts)).map(|(dt, step)| {
        move || {
            let set = parse_float(&dt.get.get())?;
            ((set - step).abs() > 0.01 * step).then(|| {
                view! {
                    <p class="advice">
                        {format!("The samples are {} apart, but dT is {}.", si(step, "s"), si(set, "s"))}
                        <button type="button" on:click=move |_| dt.set.run(format!("{step:e}"))>{format!("Use {}", si(step, "s"))}</button>
                    </p>
                }
            })
        }
    });
    let plot = move || {
        let (y_name, y_unit) = y.get();
        // Drawn as the program will see it.
        let stretch = dt
            .zip(step)
            .and_then(|(dt, step)| Some(parse_float(&dt.get.get())? / step))
            .unwrap_or(1.0);
        let points: Vec<_> = points.iter().map(|p| (p.0 * stretch, p.1)).collect();
        (!points.is_empty()).then(|| {
            let panel = Panel {
                title: file.clone(),
                y_name: y_name.to_owned(),
                y_unit: y_unit.to_owned(),
                series: vec![Series {
                    name: file.clone(),
                    points,
                }],
            };
            view! { <LinePlot panel /> }
        })
    };
    view! {
        {plot}
        <p class="muted">{facts}</p>
        {skip_header}
        {use_step}
        <Pager index at count />
    }
}

/// Previous and next, for a list of signals.
#[component]
pub fn Pager(index: RwSignal<usize>, at: usize, count: usize) -> impl IntoView {
    (count > 1).then(|| {
        view! {
            <div class="pager">
                <button type="button" disabled=at == 0 on:click=move |_| index.set(at.saturating_sub(1))>"Previous"</button>
                <span>{format!("{} of {count}", at + 1)}</span>
                <button type="button" disabled={at + 1 >= count} on:click=move |_| index.set(at + 1)>"Next"</button>
            </div>
        }
    })
}

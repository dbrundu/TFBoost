//! Every run, newest first.

use std::time::Duration;

use domain::views::{RunStatus, RunSummary};
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::components::A;

use crate::api;

/// Runs shown at first: a page with thousands of rows helps nobody.
const SHOWN: usize = 200;

#[component]
pub fn StatusBadge(#[prop(into)] status: Signal<RunStatus>) -> impl IntoView {
    let class = move || {
        let kind = match status.get() {
            RunStatus::Running => "busy",
            RunStatus::Completed => "good",
            RunStatus::Failed => "bad",
            RunStatus::Cancelled | RunStatus::Interrupted => "off",
        };
        format!("badge {kind}")
    };
    view! { <span class=class>{move || status.get().label()}</span> }
}

/// A moment in the user's own time zone, which only the browser knows.
#[component]
pub fn LocalTime(ms: i64) -> impl IntoView {
    let text = RwSignal::new(String::new());
    Effect::new(move |_| {
        let date = js_sys::Date::new(&(ms as f64).into());
        let language = window()
            .navigator()
            .language()
            .unwrap_or_else(|| "en".to_owned());
        text.set(
            date.to_locale_string(&language, &js_sys::wasm_bindgen::JsValue::UNDEFINED)
                .into(),
        );
    });
    view! { <time>{text}</time> }
}

pub fn duration(ms: i64) -> String {
    match ms {
        ms if ms < 10_000 => format!("{:.1} s", ms as f64 / 1000.0),
        ms if ms < 60_000 => format!("{} s", ms / 1000),
        ms => format!("{} min {} s", ms / 60_000, ms / 1000 % 60),
    }
}

#[component]
pub fn RunsPage() -> impl IntoView {
    let runs = Resource::new(|| (), |()| api::list_runs());
    let active = Memo::new(
        move |_| matches!(runs.get(), Some(Ok(list)) if list.iter().any(|r| r.status == RunStatus::Running)),
    );
    Effect::new(move |_| {
        if !active.get() {
            return;
        }
        if let Ok(timer) = set_interval_with_handle(move || runs.refetch(), Duration::from_secs(2))
        {
            on_cleanup(move || timer.clear());
        }
    });
    view! {
        <Title text="Runs" />
        <h1>"Runs"</h1>
        <Transition>
            {move || Suspend::new(async move {
                match runs.await {
                    Err(err) => view! { <p class="problem">{err.to_string()}</p> }.into_any(),
                    Ok(list) if list.is_empty() => {
                        view! { <p class="empty">"No runs yet. Start one from the "<A href="/">"analysis"</A>" page."</p> }.into_any()
                    }
                    Ok(list) => view! { <Table list /> }.into_any(),
                }
            })}
        </Transition>
    }
}

#[component]
fn Table(list: Vec<RunSummary>) -> impl IntoView {
    let hidden = list.len().saturating_sub(SHOWN);
    let rows = list
        .into_iter()
        .take(SHOWN)
        .map(|run| {
            let took = run
                .finished_ms
                .map(|end| duration(end - run.started_ms))
                .unwrap_or_default();
            view! {
                <tr>
                    <td><A href=format!("/runs/{}", run.id)>{run.title}</A></td>
                    <td><StatusBadge status=Signal::stored(run.status) /></td>
                    <td class="path">{run.subject}</td>
                    <td><LocalTime ms=run.started_ms /></td>
                    <td class="number">{took}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <div class="card scroll">
            <table>
                <thead>
                    <tr><th>"Run"</th><th>"Status"</th><th>"Input"</th><th>"Started"</th><th class="number">"Took"</th></tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
        {(hidden > 0).then(|| view! { <p class="muted">{format!("{hidden} older runs are in the results folder.")}</p> })}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(duration(1234), "1.2 s");
        assert_eq!(duration(59_999), "59 s");
        assert_eq!(duration(125_000), "2 min 5 s");
    }
}

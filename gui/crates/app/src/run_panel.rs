//! The bar that starts a run, with the configuration file it will use.

use std::fmt::Write;

use domain::Job;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;

use crate::api;
use crate::error::ApiError;
use crate::forms::Check;

/// Moves to a field, opening the group it may be hidden in.
fn go_to(field: &str) {
    let Some(element) = document().get_element_by_id(field) else {
        return;
    };
    if let Ok(Some(group)) = element.closest("details") {
        let _ = group.set_attribute("open", "");
    }
    element.scroll_into_view();
    let _ = web_sys::wasm_bindgen::JsCast::unchecked_into::<web_sys::HtmlElement>(element).focus();
}

/// Text as part of a URL. Slashes stay, so it takes whole paths.
pub fn url_encoded(text: &str) -> String {
    let mut url = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            url.push(char::from(byte));
        } else {
            let _ = write!(url, "%{byte:02X}");
        }
    }
    url
}

/// A link that holds the file itself.
fn data_url(text: &str) -> String {
    format!("data:text/plain;charset=utf-8,{}", url_encoded(text))
}

/// The configuration file, to read and to save.
#[component]
pub fn ConfigFile(name: &'static str, #[prop(into)] text: Signal<String>) -> impl IntoView {
    view! {
        <p class="file">
            <code>{name}</code>
            <a download=name href=move || text.with(|t| data_url(t))>"Download"</a>
        </p>
        <pre class="code" tabindex="0">{move || text.get()}</pre>
    }
}

#[component]
pub fn RunPanel(job: Signal<Job>) -> impl IntoView {
    let check = expect_context::<Check>();
    let navigate = use_navigate();
    let starting = RwSignal::new(false);
    let failure = RwSignal::new(None::<ApiError>);
    let name = job.with_untracked(Job::config_name);

    let first_problem = move || check.problems().first().map(|p| p.field.clone());
    let show_problem = move || {
        // After the messages are on the page.
        request_animation_frame(move || {
            if let Some(field) = untrack(first_problem) {
                go_to(&field);
            }
        });
    };
    let run = move |_| {
        check.attempted.set(true);
        failure.set(None);
        if check.config.with_untracked(Result::is_err) {
            show_problem();
            return;
        }
        starting.set(true);
        let navigate = navigate.clone();
        let job = job.get_untracked();
        spawn_local(async move {
            match api::start_run(job).await {
                Ok(id) => navigate(&format!("/runs/{id}"), Default::default()),
                Err(ApiError::Invalid(problems)) => {
                    check.server.set(problems);
                    show_problem();
                }
                Err(err) => failure.set(Some(err)),
            }
            starting.try_set(false);
        });
    };
    let problems = move || {
        if !check.attempted.get() {
            return None;
        }
        let text = match check.problems().len() {
            0 => return None,
            1 => "1 setting needs attention.".to_owned(),
            n => format!("{n} settings need attention."),
        };
        Some(view! {
            <p class="problem">
                {text}
                <button type="button" class="link" on:click=move |_| show_problem()>"Show it"</button>
            </p>
        })
    };
    let config = Signal::derive(move || check.config.get().ok());
    view! {
        <section class="card run">
            <div aria-live="polite">
                {problems}
                {move || failure.get().map(|err| view! { <p class="problem">{err.to_string()}</p> })}
            </div>
            <button type="button" class="primary" disabled=move || starting.get() on:click=run>
                {move || if starting.get() { "Starting…" } else { "Run" }}
            </button>
            <details>
                <summary>"Configuration file"</summary>
                {move || match config.get() {
                    Some(text) => view! { <ConfigFile name text=text /> }.into_any(),
                    None => view! { <p class="muted">"It appears here when every setting is filled in."</p> }.into_any(),
                }}
            </details>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_plain_ascii() {
        assert_eq!(url_encoded("data/a#1 50%.txt"), "data/a%231%2050%25.txt");
        assert_eq!(
            data_url("a = 1;\nΩ"),
            "data:text/plain;charset=utf-8,a%20%3D%201%3B%0A%CE%A9"
        );
    }
}

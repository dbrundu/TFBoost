//! Form fields. Each is bound to one field of a form and shows its problem.

use domain::number::{parse_float, si};
use domain::views::Listing;
use leptos::html::Dialog;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::error::ApiError;
use crate::forms::Check;

/// One field of a form: how to read and how to change it. `name` is the
/// field's name in the struct, which is also how problems refer to it.
pub struct Bind<T: Send + Sync + 'static> {
    pub name: &'static str,
    pub get: Signal<T>,
    pub set: Callback<T>,
}

impl<T: Send + Sync> Clone for Bind<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Send + Sync> Copy for Bind<T> {}

macro_rules! bind {
    ($form:expr, $field:ident) => {{
        let form = $form;
        $crate::fields::Bind {
            name: stringify!($field),
            get: Signal::derive(move || form.with(|f| f.$field.clone())),
            set: Callback::new(move |value| form.update(|f| f.$field = value)),
        }
    }};
}
pub(crate) use bind;

fn note_id(name: &str) -> String {
    format!("{name}-note")
}

/// The line below a field: its problem, or else its hint.
#[component]
fn Note(name: &'static str, message: Memo<Option<String>>, hint: &'static str) -> impl IntoView {
    view! {
        <p id=note_id(name) class="note" class:problem=move || message.with(Option::is_some)>
            {move || message.get().unwrap_or_else(|| hint.to_owned())}
        </p>
    }
}

#[component]
pub fn TextField(
    bind: Bind<String>,
    #[prop(into)] label: String,
    /// For numbers with a unit: the value is echoed as it is understood.
    #[prop(default = "")]
    unit: &'static str,
    #[prop(default = "")] hint: &'static str,
    /// The symbol in the circuit diagram: base and subscript.
    #[prop(optional_no_strip)]
    symbol: Option<(&'static str, &'static str)>,
) -> impl IntoView {
    let check = expect_context::<Check>();
    let Bind { name, get, set } = bind;
    let message = Memo::new(move |_| check.message(name, get.with(String::is_empty)));
    let reading = move || {
        (!unit.is_empty())
            .then(|| get.with(|v| parse_float(v)).map(|v| si(v, unit)))
            .flatten()
            .unwrap_or_default()
    };
    view! {
        <div class="field">
            <label for=name>
                {label}
                {symbol.map(|(base, sub)| view! { <i class="symbol">{base}<sub>{sub}</sub></i> })}
            </label>
            <div class="control">
                <input
                    id=name
                    type="text"
                    autocomplete="off"
                    spellcheck="false"
                    value=get.get_untracked()
                    prop:value=move || get.get()
                    on:input=move |ev| set.run(event_target_value(&ev))
                    aria-invalid=move || message.with(Option::is_some).then_some("true")
                    aria-describedby=note_id(name)
                />
                <output class="reading" for=name>{reading}</output>
            </div>
            <Note name message hint />
        </div>
    }
}

#[component]
pub fn SelectField<T>(
    bind: Bind<T>,
    label: &'static str,
    options: Vec<(T, &'static str)>,
    #[prop(default = "")] hint: &'static str,
) -> impl IntoView
where
    T: Copy + PartialEq + Send + Sync + 'static,
{
    let Bind { name, get, set } = bind;
    let values: Vec<T> = options.iter().map(|o| o.0).collect();
    let on_change = move |ev| {
        if let Some(value) = event_target_value(&ev)
            .parse()
            .ok()
            .and_then(|i: usize| values.get(i))
        {
            set.run(*value);
        }
    };
    let options = options
        .into_iter()
        .enumerate()
        .map(|(i, (value, text))| {
            view! {
                <option
                    value=i.to_string()
                    selected=get.get_untracked() == value
                    prop:selected=move || get.get() == value
                >
                    {text}
                </option>
            }
        })
        .collect_view();
    view! {
        <div class="field">
            <label for=name>{label}</label>
            <select id=name on:change=on_change aria-describedby=note_id(name)>
                {options}
            </select>
            <p id=note_id(name) class="note">{hint}</p>
        </div>
    }
}

#[component]
pub fn Toggle(
    bind: Bind<bool>,
    label: &'static str,
    #[prop(default = "")] hint: &'static str,
) -> impl IntoView {
    let check = expect_context::<Check>();
    let Bind { name, get, set } = bind;
    let message = Memo::new(move |_| check.message(name, false));
    view! {
        <div class="field toggle">
            <label for=name>
                <input
                    id=name
                    type="checkbox"
                    checked=get.get_untracked()
                    prop:checked=move || get.get()
                    on:change=move |ev| set.run(event_target_checked(&ev))
                    aria-describedby=note_id(name)
                />
                {label}
            </label>
            <Note name message hint />
        </div>
    }
}

/// What a [`PathField`] asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Folder,
    File,
    Either,
}

/// A path, typed or chosen in a dialog.
#[component]
pub fn PathField(
    bind: Bind<String>,
    label: &'static str,
    pick: Pick,
    #[prop(default = "")] hint: &'static str,
    /// Gets the most common file ending of a chosen folder.
    #[prop(optional, into)]
    on_folder: Option<Callback<String>>,
) -> impl IntoView {
    let check = expect_context::<Check>();
    let Bind { name, get, set } = bind;
    let message = Memo::new(move |_| check.message(name, get.with(String::is_empty)));

    let dialog = NodeRef::<Dialog>::new();
    let listing = RwSignal::new(None::<Result<Listing, ApiError>>);
    let go = Callback::new(move |path: String| {
        spawn_local(async move {
            let result = api::browse(Some(path)).await;
            listing.try_set(Some(result));
        });
    });
    let close = move || {
        if let Some(dialog) = dialog.get_untracked() {
            dialog.close();
        }
    };
    let choose = Callback::new(move |path: String| {
        set.run(path);
        close();
    });
    let choose_folder = Callback::new(move |folder: Listing| {
        if let (Some(callback), Some(extension)) = (on_folder, folder.common_extension) {
            callback.run(extension);
        }
        choose.run(folder.path);
    });
    let open = move |_| {
        go.run(get.get_untracked());
        if let Some(dialog) = dialog.get_untracked() {
            let _ = dialog.show_modal();
        }
    };
    let title = match pick {
        Pick::Folder => "Choose a folder",
        Pick::File => "Choose a file",
        Pick::Either => "Choose a file or a folder",
    };

    view! {
        <div class="field wide">
            <label for=name>{label}</label>
            <div class="control">
                <input
                    id=name
                    class="path"
                    type="text"
                    autocomplete="off"
                    spellcheck="false"
                    value=get.get_untracked()
                    prop:value=move || get.get()
                    on:input=move |ev| set.run(event_target_value(&ev))
                    aria-invalid=move || message.with(Option::is_some).then_some("true")
                    aria-describedby=note_id(name)
                />
                <button type="button" on:click=open aria-label=format!("Browse: {label}")>"Browse…"</button>
            </div>
            <Note name message hint />
            <dialog node_ref=dialog aria-label=title>
                <header>
                    <h2>{title}</h2>
                    <button type="button" class="quiet" on:click=move |_| close()>"Close"</button>
                </header>
                {move || match listing.get() {
                    None => view! { <p class="empty">"Loading…"</p> }.into_any(),
                    Some(Err(err)) => view! { <p class="empty problem">{err.to_string()}</p> }.into_any(),
                    Some(Ok(folder)) => view! { <Folder folder pick go choose choose_folder /> }.into_any(),
                }}
            </dialog>
        </div>
    }
}

/// One folder in the browse dialog.
#[component]
fn Folder(
    folder: Listing,
    pick: Pick,
    go: Callback<String>,
    choose: Callback<String>,
    choose_folder: Callback<Listing>,
) -> impl IntoView {
    let inside = {
        let base = folder.path.trim_end_matches('/').to_owned();
        move |name: &str| format!("{base}/{name}")
    };
    let current = folder.path.clone();
    let places = folder
        .places
        .iter()
        .map(|place| {
            let here = current.starts_with(&place.path);
            let path = place.path.clone();
            view! {
                <button type="button" class="chip" aria-pressed=here.to_string() on:click=move |_| go.run(path.clone())>
                    {place.label.clone()}
                </button>
            }
        })
        .collect_view();
    let parent = folder.parent.clone().map(|path| {
        view! {
            <li><button type="button" class="entry folder" on:click=move |_| go.run(path.clone())>".. (up)"</button></li>
        }
    });
    let folders = folder
        .folders
        .iter()
        .map(|name| {
            let path = inside(name);
            view! {
                <li>
                    <button type="button" class="entry folder" on:click=move |_| go.run(path.clone())>
                        {format!("{name}/")}
                    </button>
                </li>
            }
        })
        .collect_view();
    let files = folder
        .files
        .iter()
        .map(|name| {
            if pick == Pick::Folder {
                view! { <li><span class="entry">{name.clone()}</span></li> }.into_any()
            } else {
                let path = inside(name);
                view! {
                    <li>
                        <button type="button" class="entry" on:click=move |_| choose.run(path.clone())>{name.clone()}</button>
                    </li>
                }
                .into_any()
            }
        })
        .collect_view();
    let hidden = folder.file_count - folder.files.len();
    let count = match folder.file_count {
        1 => "1 file".to_owned(),
        n => format!("{n} files"),
    };
    let empty = folder.folders.is_empty() && folder.files.is_empty();
    let path = folder.path.clone();
    let use_folder = (pick != Pick::File).then(|| {
        view! {
            <button type="button" class="primary" on:click=move |_| choose_folder.run(folder.clone())>"Use this folder"</button>
        }
    });
    view! {
        <div class="places">{places}<code>{path}</code></div>
        <ul class="entries">
            {parent}
            {folders}
            {files}
            {(hidden > 0).then(|| view! { <li class="entry muted">{format!("and {hidden} more files")}</li> })}
            {empty.then(|| view! { <li class="entry muted">"This folder is empty."</li> })}
        </ul>
        <footer><span class="muted">{count}</span>{use_folder}</footer>
    }
}

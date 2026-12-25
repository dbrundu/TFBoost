//! The Content Security Policy. Server only.

use leptos::config::{Env, LeptosOptions};
use leptos::nonce::use_nonce;
use leptos::prelude::use_context;
use leptos_axum::ResponseOptions;

/// The CSP header value. Pages carry a nonce for Leptos' inline scripts;
/// other responses have none. `'wasm-unsafe-eval'` lets the browser compile
/// the WASM bundle, and nothing more.
pub fn content_security_policy(nonce: Option<&str>, dev_reload_port: Option<u32>) -> String {
    let nonce = nonce.map(|n| format!(" 'nonce-{n}'")).unwrap_or_default();
    let reload = dev_reload_port
        .map(|p| format!(" ws://127.0.0.1:{p} ws://localhost:{p}"))
        .unwrap_or_default();
    format!(
        "default-src 'none'; script-src 'self'{nonce} 'wasm-unsafe-eval'; style-src 'self'{nonce}; \
         img-src 'self'; font-src 'self'; connect-src 'self'{reload}; base-uri 'none'; \
         form-action 'self'; frame-ancestors 'none'; object-src 'none'"
    )
}

pub(crate) fn set_page_policy(options: &LeptosOptions) {
    if let (Some(response), Some(nonce)) = (use_context::<ResponseOptions>(), use_nonce()) {
        let reload = (options.env == Env::DEV).then_some(options.reload_port);
        if let Ok(value) =
            http::HeaderValue::from_str(&content_security_policy(Some(&nonce), reload))
        {
            response.insert_header(http::header::CONTENT_SECURITY_POLICY, value);
        }
    }
}

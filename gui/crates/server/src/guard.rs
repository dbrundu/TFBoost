//! Keeps other web sites out. The GUI has no login: it listens on this
//! machine only, but any page open in the browser can send requests here.

use std::sync::Arc;

use app::security::content_security_policy;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// The names this server answers to. Anything else may be a foreign name
/// pointed at this machine (DNS rebinding).
#[derive(Clone, Debug)]
pub struct Hosts(Arc<[String]>);

impl Hosts {
    pub fn new(extra: &[String]) -> Self {
        let extra = extra
            .iter()
            .map(|h| h.trim().to_ascii_lowercase())
            .filter(|h| !h.is_empty());
        Self(
            ["localhost", "127.0.0.1", "[::1]"]
                .map(str::to_owned)
                .into_iter()
                .chain(extra)
                .collect(),
        )
    }

    /// Whether a `Host` header, with or without its port, is one of them.
    fn allow(&self, host: &str) -> bool {
        let host = host.trim().to_ascii_lowercase();
        let name = match host.rsplit_once(':') {
            Some((name, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => {
                name
            }
            _ => host.as_str(),
        };
        self.0.iter().any(|allowed| allowed == name)
    }
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}

/// A request that changes something must come from our own pages.
fn allowed(hosts: &Hosts, method: &Method, headers: &HeaderMap, host: Option<&str>) -> bool {
    let Some(host) = host.filter(|h| hosts.allow(h)) else {
        return false;
    };
    if matches!(*method, Method::GET | Method::HEAD) {
        return true;
    }
    match header(headers, "origin") {
        Some(origin) => origin
            .strip_prefix("http://")
            .or_else(|| origin.strip_prefix("https://"))
            .is_some_and(|from| from.eq_ignore_ascii_case(host.trim())),
        None => header(headers, "sec-fetch-site") == Some("same-origin"),
    }
}

pub async fn enforce(State(hosts): State<Hosts>, request: Request, next: Next) -> Response {
    let host =
        header(request.headers(), "host").or_else(|| request.uri().authority().map(|a| a.as_str()));
    if allowed(&hosts, request.method(), request.headers(), host) {
        next.run(request).await
    } else {
        tracing::warn!(method = %request.method(), path = %request.uri().path(), host, "refused a request from elsewhere");
        (StatusCode::FORBIDDEN, "Forbidden").into_response()
    }
}

/// Security headers on every answer. Pages bring their own policy.
pub async fn headers(
    State(reload_port): State<Option<u32>>,
    request: Request,
    next: Next,
) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    if !headers.contains_key(header::CONTENT_SECURITY_POLICY)
        && let Ok(policy) = HeaderValue::from_str(&content_security_policy(None, reload_port))
    {
        headers.insert(header::CONTENT_SECURITY_POLICY, policy);
    }
    for (name, value) in [
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::X_FRAME_OPTIONS, "DENY"),
        (header::REFERRER_POLICY, "no-referrer"),
        (
            HeaderName::from_static("cross-origin-resource-policy"),
            "same-origin",
        ),
        (
            HeaderName::from_static("cross-origin-opener-policy"),
            "same-origin",
        ),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    // File names stay the same between versions: always ask again.
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-cache"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(method: &Method, host: &str, pairs: &[(&'static str, &'static str)]) -> bool {
        let headers = pairs
            .iter()
            .map(|(k, v)| (HeaderName::from_static(k), HeaderValue::from_static(v)))
            .collect();
        allowed(
            &Hosts::new(&["Lab.example".to_owned()]),
            method,
            &headers,
            Some(host),
        )
    }

    #[test]
    fn only_known_hosts() {
        for host in [
            "localhost:8430",
            "127.0.0.1",
            "[::1]:8430",
            "[::1]",
            "lab.example:80",
        ] {
            assert!(check(&Method::GET, host, &[]), "{host}");
        }
        for host in [
            "evil.example:8430",
            "localhost.evil.example",
            "127.0.0.2",
            "",
        ] {
            assert!(!check(&Method::GET, host, &[]), "{host}");
        }
    }

    #[test]
    fn changes_only_from_our_pages() {
        let own = "127.0.0.1:8430";
        assert!(check(
            &Method::POST,
            own,
            &[("origin", "http://127.0.0.1:8430")]
        ));
        assert!(check(
            &Method::POST,
            own,
            &[("sec-fetch-site", "same-origin")]
        ));
        assert!(!check(&Method::POST, own, &[]));
        for origin in ["http://evil.example", "http://127.0.0.1:9999", "null"] {
            let origin: &'static str = origin;
            assert!(
                !check(&Method::POST, own, &[("origin", origin)]),
                "{origin}"
            );
        }
    }
}

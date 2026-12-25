//! The error every server function returns.

use domain::FieldError;
use leptos::server_fn::codec::JsonEncoding;
use leptos::server_fn::error::{FromServerFnError, ServerFnErrorErr};
use serde::{Deserialize, Serialize};

/// Messages are written for the user; details stay in the server log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum ApiError {
    #[error("Some settings need attention.")]
    Invalid(Vec<FieldError>),
    #[error("{0}")]
    Refused(String),
    #[error("This doesn't exist any more.")]
    NotFound,
    /// The page and the server don't understand each other: the GUI was
    /// updated while the page stayed open.
    #[error("The GUI was updated. Reload the page, then try again.")]
    Outdated,
    #[error("The GUI's server doesn't answer. Check that it is running, then try again.")]
    Unreachable,
    #[error("Something went wrong. The details are in the server's log.")]
    Internal,
}

impl FromServerFnError for ApiError {
    type Encoder = JsonEncoding;

    fn from_server_fn_error(value: ServerFnErrorErr) -> Self {
        match value {
            ServerFnErrorErr::Request(_) | ServerFnErrorErr::Response(_) => Self::Unreachable,
            ServerFnErrorErr::Args(_)
            | ServerFnErrorErr::MissingArg(_)
            | ServerFnErrorErr::Deserialization(_) => Self::Outdated,
            _ => Self::Internal,
        }
    }
}

#[cfg(feature = "ssr")]
impl ApiError {
    pub(crate) fn internal(err: impl std::fmt::Display) -> Self {
        tracing::error!(error = %err, "a request failed");
        Self::Internal
    }
}

#[cfg(feature = "ssr")]
impl From<engine::EngineError> for ApiError {
    fn from(err: engine::EngineError) -> Self {
        use engine::EngineError as E;
        match err {
            E::Invalid(problems) => Self::Invalid(problems),
            E::Refused(message) => Self::Refused(message),
            E::NotFound => Self::NotFound,
            // Permissions and a full disk are the user's to fix.
            E::Io(err) => match err.kind() {
                std::io::ErrorKind::PermissionDenied => {
                    Self::Refused("The GUI isn't allowed to read or write there.".to_owned())
                }
                std::io::ErrorKind::StorageFull => Self::Refused("The disk is full.".to_owned()),
                _ => Self::internal(err),
            },
        }
    }
}

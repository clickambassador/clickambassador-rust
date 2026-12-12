//! Errors: the API's `{ "error": { code, message, details? } }`, one variant per code.

use std::time::Duration;

/// One input field the API rejected (`invalid` errors).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct FieldError {
    /// Where in the input, like `budgetCents` or `terms.rateBps`.
    #[serde(default)]
    pub path: String,
    /// What is wrong with it.
    #[serde(default)]
    pub message: String,
}

/// An error answer from the API.
#[derive(Debug, Clone, PartialEq)]
pub struct ApiError {
    /// HTTP status.
    pub status: u16,
    /// The API's error code: `unauthorized`, `forbidden`, `not_found`, `invalid`, `conflict`, `rate_limited`,
    /// `unsupported` or `internal`.
    pub code: String,
    /// What went wrong, written for a person.
    pub message: String,
    /// The rejected fields, for `invalid`.
    pub details: Vec<FieldError>,
    /// `X-Request-Id` (or `CF-Ray`) of the response, when present: quote it to support.
    pub request_id: Option<String>,
    /// `Retry-After`, when the response carried one.
    pub retry_after: Option<Duration>,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({} {})", self.message, self.status, self.code)?;
        for d in &self.details {
            write!(f, "; {}: {}", d.path, d.message)?;
        }
        Ok(())
    }
}

/// Everything a call can fail with.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// 401: no token, or one that is unknown, revoked or expired.
    #[error("{0}")]
    Unauthorized(Box<ApiError>),
    /// 403: missing scope, wrong audience, role too low, or the daily spend cap is reached.
    #[error("{0}")]
    Forbidden(Box<ApiError>),
    /// 404: no such thing, or it belongs to another organization or creator.
    #[error("{0}")]
    NotFound(Box<ApiError>),
    /// 422: the input failed validation; see [`ApiError::details`].
    #[error("{0}")]
    Invalid(Box<ApiError>),
    /// 409: the state machine refused, or an Idempotency-Key was reused for a different request.
    #[error("{0}")]
    Conflict(Box<ApiError>),
    /// 429: too many requests this minute (after the automatic retries).
    #[error("{0}")]
    RateLimited(Box<ApiError>),
    /// 501: the platform cannot do this.
    #[error("{0}")]
    Unsupported(Box<ApiError>),
    /// 500: a fault on the API's side.
    #[error("{0}")]
    Internal(Box<ApiError>),
    /// An error answer with a code this version of the crate does not know.
    #[error("{0}")]
    Api(Box<ApiError>),
    /// The request never got an answer: connection, TLS, timeout.
    #[error("network error: {0}")]
    Transport(#[from] reqwest::Error),
    /// The answer was not the JSON this crate expected.
    #[error("could not read the response: {0}")]
    Decode(#[source] serde_json::Error),
    /// The request could not be built: unknown operation id, missing path parameter, bad configuration.
    #[error("{0}")]
    Config(String),
}

impl Error {
    /// The API's answer, when the error is one.
    pub fn api(&self) -> Option<&ApiError> {
        match self {
            Error::Unauthorized(e)
            | Error::Forbidden(e)
            | Error::NotFound(e)
            | Error::Invalid(e)
            | Error::Conflict(e)
            | Error::RateLimited(e)
            | Error::Unsupported(e)
            | Error::Internal(e)
            | Error::Api(e) => Some(e.as_ref()),
            _ => None,
        }
    }

    /// HTTP status, when the API answered.
    pub fn status(&self) -> Option<u16> {
        self.api().map(|e| e.status)
    }

    pub(crate) fn from_response(status: u16, body: &[u8], request_id: Option<String>, retry_after: Option<Duration>) -> Self {
        #[derive(serde::Deserialize)]
        struct Wire {
            error: Inner,
        }
        #[derive(serde::Deserialize)]
        struct Inner {
            code: String,
            #[serde(default)]
            message: String,
            #[serde(default)]
            details: serde_json::Value,
        }
        let (code, message, details) = match serde_json::from_slice::<Wire>(body) {
            Ok(w) => (
                w.error.code,
                w.error.message,
                serde_json::from_value(w.error.details).unwrap_or_default(),
            ),
            // Not our envelope (a proxy's error page): name it by status.
            Err(_) => {
                let code = match status {
                    401 => "unauthorized",
                    403 => "forbidden",
                    404 => "not_found",
                    409 => "conflict",
                    422 => "invalid",
                    429 => "rate_limited",
                    501 => "unsupported",
                    _ => "internal",
                };
                (code.to_string(), format!("HTTP {status}"), Vec::new())
            }
        };
        let e = Box::new(ApiError {
            status,
            code,
            message,
            details,
            request_id,
            retry_after,
        });
        match e.code.as_str() {
            "unauthorized" => Error::Unauthorized(e),
            "forbidden" => Error::Forbidden(e),
            "not_found" => Error::NotFound(e),
            "invalid" => Error::Invalid(e),
            "conflict" => Error::Conflict(e),
            "rate_limited" => Error::RateLimited(e),
            "unsupported" => Error::Unsupported(e),
            "internal" => Error::Internal(e),
            _ => Error::Api(e),
        }
    }
}

//! The client: configuration only. Sending lives in `request.rs`.

use crate::error::Error;
use crate::generated::operations::OPERATIONS;
use crate::request::{DryRun, Request};
use std::sync::Arc;
use std::time::Duration;

const DEFAULT_BASE_URL: &str = "https://clickambassador.com";

pub(crate) struct Inner {
    pub(crate) http: reqwest::Client,
    pub(crate) api_key: Option<String>,
    pub(crate) base_url: String,
    pub(crate) timeout: Duration,
    pub(crate) max_retries: u32,
    #[cfg(feature = "blocking")]
    pub(crate) runtime: std::sync::OnceLock<tokio::runtime::Runtime>,
}

/// A Click Ambassador API client. Cheap to clone; share one.
#[derive(Clone)]
pub struct Client {
    pub(crate) inner: Arc<Inner>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the token.
        f.debug_struct("Client")
            .field("base_url", &self.inner.base_url)
            .field("has_api_key", &self.inner.api_key.is_some())
            .finish()
    }
}

impl Client {
    /// A client for one token: `ca_org_...` acts for an organization, `ca_cre_...` for a creator.
    /// The base URL still comes from `CLICKAMBASSADOR_BASE_URL` when set.
    pub fn new(api_key: impl Into<String>) -> Result<Self, Error> {
        Self::builder().api_key(api_key).build()
    }

    /// A client from `CLICKAMBASSADOR_API_KEY` and `CLICKAMBASSADOR_BASE_URL`. Without a key it can still call the
    /// public marketplace reads.
    pub fn from_env() -> Result<Self, Error> {
        Self::builder().build()
    }

    /// Set the token, base URL, timeout, retries or your own `reqwest::Client`.
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    /// Any operation by its id (see [`crate::OPERATIONS`] or `GET /api/v1/operations`), for what the typed methods do
    /// not cover yet. Fill it with [`Request::path_param`], [`Request::query_param`] and [`Request::json_body`]; the
    /// answer is the whole response body.
    ///
    /// ```no_run
    /// # async fn run(client: clickambassador::Client) -> Result<(), clickambassador::Error> {
    /// let body = client.request("campaigns.get").path_param("id", "3f2b...").await?;
    /// println!("{}", body["data"]["name"]);
    /// # Ok(()) }
    /// ```
    pub fn request(&self, operation_id: &str) -> Request<'_, serde_json::Value, DryRun> {
        match OPERATIONS.iter().find(|op| op.id == operation_id) {
            Some(op) => Request::new(self, op),
            None => Request::new(self, &OPERATIONS[0]).fail(format!("unknown operation id `{operation_id}`")),
        }
    }
}

/// Builds a [`Client`].
#[derive(Default)]
pub struct ClientBuilder {
    api_key: Option<String>,
    base_url: Option<String>,
    timeout: Option<Duration>,
    max_retries: Option<u32>,
    http: Option<reqwest::Client>,
}

impl ClientBuilder {
    /// The API token. Default: `CLICKAMBASSADOR_API_KEY`.
    pub fn api_key(mut self, api_key: impl Into<String>) -> Self {
        self.api_key = Some(api_key.into());
        self
    }

    /// Where the API lives. Default: `CLICKAMBASSADOR_BASE_URL`, then `https://clickambassador.com`.
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = Some(base_url.into());
        self
    }

    /// Time allowed for each attempt. Default: 30 seconds.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Retries after the first attempt, on 429, 5xx and network errors. Default: 2.
    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = Some(max_retries);
        self
    }

    /// Your own `reqwest::Client` (proxy, TLS, connection pool).
    pub fn http_client(mut self, http: reqwest::Client) -> Self {
        self.http = Some(http);
        self
    }

    /// Finish.
    pub fn build(self) -> Result<Client, Error> {
        let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let base_url = self
            .base_url
            .or_else(|| env("CLICKAMBASSADOR_BASE_URL"))
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
        if !(base_url.starts_with("https://") || base_url.starts_with("http://")) {
            return Err(Error::Config(format!(
                "base URL must start with https:// or http://, got `{base_url}`"
            )));
        }
        Ok(Client {
            inner: Arc::new(Inner {
                http: match self.http {
                    Some(http) => http,
                    None => reqwest::Client::builder().build()?,
                },
                // An empty key means none: the public reads need no credentials.
                api_key: self.api_key.or_else(|| env("CLICKAMBASSADOR_API_KEY")).filter(|k| !k.is_empty()),
                base_url: base_url.trim_end_matches('/').to_string(),
                timeout: self.timeout.unwrap_or(Duration::from_secs(30)),
                max_retries: self.max_retries.unwrap_or(2),
                #[cfg(feature = "blocking")]
                runtime: std::sync::OnceLock::new(),
            }),
        })
    }
}

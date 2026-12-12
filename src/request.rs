//! One call: built by a generated method, sent here. Retries, idempotency keys and error mapping live in `send`.

use crate::client::Client;
use crate::error::Error;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::future::{Future, IntoFuture};
use std::marker::PhantomData;
use std::pin::Pin;
use std::time::Duration;

/// How a list operation pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pagination {
    /// Not a paged list.
    None,
    /// `limit` and `offset`.
    Offset,
    /// `page`.
    Page,
}

/// One API operation, as the API document describes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Operation {
    /// Dot-case id, like `campaigns.create`.
    pub id: &'static str,
    /// HTTP method.
    pub method: &'static str,
    /// Path template, like `/api/v1/campaigns/{id}`.
    pub path: &'static str,
    /// `business`, `creator` or `any`.
    pub audience: &'static str,
    /// Scopes the token must hold.
    pub scopes: &'static [&'static str],
    /// Changes something.
    pub mutates: bool,
    /// Repeating the same input lands on the same state.
    pub idempotent: bool,
    /// Deletes or irreversibly ends something.
    pub destructive: bool,
    /// Moves money: also needs `money:write`, counts against the token's daily cap.
    pub money_movement: bool,
    /// Accepts `dry_run=true`.
    pub dry_run: bool,
    /// Needs no credentials.
    pub public: bool,
    /// How the list pages, if it is one.
    pub pagination: Pagination,
}

/// Marks a [`Request`] whose operation supports `dry_run`.
#[derive(Debug, Clone, Copy)]
pub struct DryRun;
/// Marks a [`Request`] whose operation has no dry run.
#[derive(Debug, Clone, Copy)]
pub struct NoDryRun;

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Envelope<T> {
    pub data: T,
}

#[derive(Clone, Copy, PartialEq)]
enum Decode {
    Body,
    Data,
    Csv,
}

/// A call that has not been sent yet. `.await` it (or `.send().await`); with the `blocking` feature,
/// `.send_blocking()`.
#[must_use = "a request does nothing until it is awaited or sent"]
pub struct Request<'a, T, D = NoDryRun> {
    pub(crate) client: &'a Client,
    pub(crate) op: &'static Operation,
    path: Vec<(String, String)>,
    query: Vec<(String, String)>,
    body: Option<serde_json::Value>,
    decode: Decode,
    error: Option<String>,
    idempotency_key: Option<String>,
    api_key: Option<String>,
    dry_run: bool,
    timeout: Option<Duration>,
    max_retries: Option<u32>,
    marker: PhantomData<fn() -> (T, D)>,
}

impl<T, D> Clone for Request<'_, T, D> {
    fn clone(&self) -> Self {
        Request {
            client: self.client,
            op: self.op,
            path: self.path.clone(),
            query: self.query.clone(),
            body: self.body.clone(),
            decode: self.decode,
            error: self.error.clone(),
            idempotency_key: self.idempotency_key.clone(),
            api_key: self.api_key.clone(),
            dry_run: self.dry_run,
            timeout: self.timeout,
            max_retries: self.max_retries,
            marker: PhantomData,
        }
    }
}

impl<'a, T, D> Request<'a, T, D> {
    pub(crate) fn new(client: &'a Client, op: &'static Operation) -> Self {
        Request {
            client,
            op,
            path: Vec::new(),
            query: Vec::new(),
            body: None,
            decode: Decode::Body,
            error: None,
            idempotency_key: None,
            api_key: None,
            dry_run: false,
            timeout: None,
            max_retries: None,
            marker: PhantomData,
        }
    }

    pub(crate) fn fail(mut self, message: String) -> Self {
        self.error.get_or_insert(message);
        self
    }

    pub(crate) fn data(mut self) -> Self {
        self.decode = Decode::Data;
        self
    }

    pub(crate) fn csv(mut self) -> Self {
        self.decode = Decode::Csv;
        self
    }

    pub(crate) fn query(mut self, pairs: Vec<(&'static str, String)>) -> Self {
        self.query.extend(pairs.into_iter().map(|(k, v)| (k.to_string(), v)));
        self
    }

    pub(crate) fn query_value(&self, name: &str) -> Option<&str> {
        self.query.iter().rev().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    /// The operation this request runs.
    pub fn operation(&self) -> &'static Operation {
        self.op
    }

    /// Fill a `{name}` of the operation's path. The typed methods do this for you.
    pub fn path_param(mut self, name: &str, value: impl ToString) -> Self {
        self.path.push((name.to_string(), value.to_string()));
        self
    }

    /// Set a query parameter, replacing an earlier value of the same name.
    pub fn query_param(mut self, name: &str, value: impl ToString) -> Self {
        self.query.retain(|(k, _)| k != name);
        self.query.push((name.to_string(), value.to_string()));
        self
    }

    /// Set the JSON body. The typed methods do this for you.
    pub fn json_body(mut self, body: &(impl Serialize + ?Sized)) -> Self {
        match serde_json::to_value(body) {
            Ok(v) => self.body = Some(v),
            Err(e) => return self.fail(format!("could not serialize the request body: {e}")),
        }
        self
    }

    /// Your own `Idempotency-Key`. Without one, every mutating call gets a fresh key, which its retries share.
    /// Reuse a key of your own to make a retry across process restarts safe: the first result is replayed for 24 hours.
    pub fn idempotency_key(mut self, key: impl Into<String>) -> Self {
        self.idempotency_key = Some(key.into());
        self
    }

    /// A different bearer for this call only, such as a campaign's conversion secret (`cas_...`) for
    /// `conversions.report`.
    pub fn api_key(mut self, api_key: impl Into<String>) -> Self {
        self.api_key = Some(api_key.into());
        self
    }

    /// Time allowed for each attempt of this call.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Retries for this call; 0 turns them off.
    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = Some(max_retries);
        self
    }
}

impl<T> Request<'_, T, DryRun> {
    /// Validate and answer as the real call would, changing nothing and moving no money.
    pub fn dry_run(mut self, dry_run: bool) -> Self {
        self.dry_run = dry_run;
        self
    }
}

impl<T: DeserializeOwned, D> Request<'_, T, D> {
    /// Send the request.
    pub async fn send(self) -> Result<T, Error> {
        if let Some(message) = self.error {
            return Err(Error::Config(message));
        }
        let (client, op) = (&self.client.inner, self.op);
        let mut path = op.path.to_string();
        for (name, value) in &self.path {
            if value.is_empty() {
                return Err(Error::Config(format!("path parameter `{name}` of {} is empty", op.id)));
            }
            path = path.replace(&format!("{{{name}}}"), &encode_segment(value));
        }
        if path.contains('{') {
            return Err(Error::Config(format!("{} needs every path parameter of {}", op.id, op.path)));
        }
        let mut query = self.query;
        if self.dry_run {
            query.push(("dry_run".to_string(), "true".to_string()));
        }
        let method = reqwest::Method::from_bytes(op.method.as_bytes()).map_err(|e| Error::Config(e.to_string()))?;
        let key = match (self.idempotency_key, op.mutates) {
            (Some(key), _) => Some(key),
            (None, true) => Some(uuid::Uuid::new_v4().to_string()),
            (None, false) => None,
        };
        // A retry may only repeat what cannot act twice.
        let retryable = op.idempotent || key.is_some();
        let retries = if retryable {
            self.max_retries.unwrap_or(client.max_retries)
        } else {
            0
        };
        let token = self.api_key.as_deref().or(client.api_key.as_deref());
        let body = match &self.body {
            Some(v) => Some(serde_json::to_vec(v).map_err(Error::Decode)?),
            None => None,
        };

        let mut attempt = 0;
        loop {
            let mut req = client
                .http
                .request(method.clone(), format!("{}{}", client.base_url, path))
                .query(&query)
                .timeout(self.timeout.unwrap_or(client.timeout))
                .header("User-Agent", concat!("clickambassador-rust/", env!("CARGO_PKG_VERSION")))
                .header(
                    "Accept",
                    if self.decode == Decode::Csv {
                        "text/csv"
                    } else {
                        "application/json"
                    },
                );
            if let Some(token) = token {
                req = req.bearer_auth(token);
            }
            if let Some(key) = &key {
                req = req.header("Idempotency-Key", key);
            }
            if let Some(body) = &body {
                req = req.header("Content-Type", "application/json").body(body.clone());
            }
            let failure = match req.send().await {
                Err(e) => Error::Transport(e),
                Ok(res) => {
                    let status = res.status().as_u16();
                    let header = |name: &str| res.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
                    let request_id = header("x-request-id").or_else(|| header("cf-ray"));
                    let retry_after = header("retry-after")
                        .and_then(|v| v.trim().parse::<u64>().ok())
                        .map(Duration::from_secs);
                    match res.bytes().await {
                        Err(e) => Error::Transport(e),
                        Ok(bytes) if (200..300).contains(&status) => return decode(self.decode, &bytes),
                        Ok(bytes) => Error::from_response(status, &bytes, request_id, retry_after),
                    }
                }
            };
            let transient = match &failure {
                Error::Transport(_) => true,
                // 501 is "the platform cannot do this": asking again changes nothing.
                other => other.status().is_some_and(|s| s == 429 || (s >= 500 && s != 501)),
            };
            if !transient || attempt >= retries {
                return Err(failure);
            }
            let asked = failure.api().and_then(|e| e.retry_after);
            tokio::time::sleep(backoff(attempt, asked)).await;
            attempt += 1;
        }
    }

    /// Send the request and wait for the answer, without an async runtime. Do not call it from async code.
    #[cfg(feature = "blocking")]
    pub fn send_blocking(self) -> Result<T, Error> {
        let client = self.client.clone();
        client.runtime().block_on(self.send())
    }
}

#[cfg(feature = "blocking")]
impl Client {
    pub(crate) fn runtime(&self) -> &tokio::runtime::Runtime {
        // One worker thread keeps the connection pool alive between calls.
        self.inner.runtime.get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .expect("could not start the runtime for blocking calls")
        })
    }
}

impl<'a, T: DeserializeOwned + 'a, D: 'a> IntoFuture for Request<'a, T, D> {
    type Output = Result<T, Error>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send + 'a>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(self.send())
    }
}

fn decode<T: DeserializeOwned>(how: Decode, bytes: &[u8]) -> Result<T, Error> {
    match how {
        Decode::Body => serde_json::from_slice(bytes),
        Decode::Data => serde_json::from_slice::<Envelope<T>>(bytes).map(|e| e.data),
        // T is String here; going through a JSON string keeps one generic path.
        Decode::Csv => serde_json::from_value(serde_json::Value::String(String::from_utf8_lossy(bytes).into_owned())),
    }
    .map_err(Error::Decode)
}

/// 0.5s, 1s, 2s ... capped at 8s, with up to 25% taken off at random; a Retry-After wins when longer (up to a minute).
fn backoff(attempt: u32, retry_after: Option<Duration>) -> Duration {
    let base = Duration::from_millis(500u64 << attempt.min(4)).min(Duration::from_secs(8));
    let jitter = base.mul_f64((uuid::Uuid::new_v4().as_u128() % 1000) as f64 / 4000.0);
    (base - jitter).max(retry_after.unwrap_or_default().min(Duration::from_secs(60)))
}

fn encode_segment(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_is_capped_and_honours_retry_after() {
        for attempt in 0..8 {
            let d = backoff(attempt, None);
            let full = Duration::from_millis(500u64 << attempt.min(4)).min(Duration::from_secs(8));
            assert!(d <= full && d >= full.mul_f64(0.74), "{attempt}: {d:?}");
        }
        assert_eq!(backoff(0, Some(Duration::from_secs(7))), Duration::from_secs(7));
        assert_eq!(backoff(0, Some(Duration::from_secs(600))), Duration::from_secs(60));
    }

    #[test]
    fn path_segments_are_escaped() {
        assert_eq!(encode_segment("a/b c?d"), "a%2Fb%20c%3Fd");
    }
}

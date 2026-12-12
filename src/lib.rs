//! Official Rust SDK for the [Click Ambassador](https://clickambassador.com) API.
//!
//! One [`Client`] reaches every operation of the API, grouped by resource the way the operation ids are:
//! `campaigns.program.check` is `client.campaigns().program().check(id)`.
//!
//! ```no_run
//! # async fn run() -> Result<(), clickambassador::Error> {
//! // Reads CLICKAMBASSADOR_API_KEY (and CLICKAMBASSADOR_BASE_URL) from the environment.
//! let client = clickambassador::Client::from_env()?;
//!
//! // A business, with an organization token (ca_org_...):
//! let campaigns = client.campaigns().list(Default::default()).await?;
//!
//! // A creator, with a personal token (ca_cre_...):
//! let balance = client.creator().balance().get().await?;
//!
//! // Anyone, without credentials:
//! let open = client.public().campaigns().list(Default::default()).await?;
//! # Ok(()) }
//! ```
//!
//! Every method returns a [`Request`]: await it, or first set `.idempotency_key(..)`, `.dry_run(true)` (only where
//! the operation supports it), `.timeout(..)` or `.max_retries(..)`. Lists have `.paginate()`.
//! Money is integer cents (`i64`) everywhere.
#![warn(missing_docs)]

mod client;
mod error;
#[rustfmt::skip]
mod generated;
mod pagination;
mod request;

pub use client::{Client, ClientBuilder};
pub use error::{ApiError, Error, FieldError};
pub use generated::operations::{API_VERSION, OPERATIONS};
pub use generated::{models, resources};
pub use pagination::{Page, Paginator};
pub use request::{DryRun, NoDryRun, Operation, Pagination, Request};

/// Version of this crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[doc(hidden)]
pub mod __private {
    pub use crate::request::Envelope;
}

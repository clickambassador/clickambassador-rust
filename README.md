# Click Ambassador SDK for Rust

The official Rust client for the [Click Ambassador](https://clickambassador.com) API. Click Ambassador is a
creator-distribution marketplace: businesses run clipping campaigns (paid per verified view) and ambassador campaigns
(paid per referral outcome); creators join, publish, earn and get paid. Everything a business or a creator can do in
the dashboard is one typed method here.

- Async on `reqwest` + `tokio`; a `blocking` feature for programs without a runtime.
- All 206 operations, generated from the API's OpenAPI document (version 1.0.0, vendored in `openapi/openapi.json`).
- Retries, idempotency keys, typed errors, pagination and dry runs built in.
- Money is integer cents (`i64`) everywhere. Never floats.

Minimum supported Rust version: **1.85**.

## Install

Today, from GitHub:

```toml
[dependencies]
clickambassador = { git = "https://github.com/clickambassador/clickambassador-rust", tag = "v0.1.0" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Once published to crates.io:

```sh
cargo add clickambassador
```

## Quickstart

Create a token on the Developers page of your dashboard (or let a person approve one with the
[device login](https://clickambassador.com/developers)) and export it:

```sh
export CLICKAMBASSADOR_API_KEY=ca_org_...   # or ca_cre_...
```

### As a business (organization token, `ca_org_...`)

```rust
use clickambassador::models::{CampaignsFundBody, CampaignsListParams};
use clickambassador::Client;

#[tokio::main]
async fn main() -> Result<(), clickambassador::Error> {
    let client = Client::from_env()?;

    // Running campaigns, every page.
    let params = CampaignsListParams { status: Some("active".into()), ..Default::default() };
    let mut campaigns = client.campaigns().list(params).paginate();
    while let Some(c) = campaigns.next().await? {
        println!("{}: {} of {} cents spent", c.name, c.spend_cents, c.budget_cents);
    }

    // Check what funding a campaign would do, without moving money.
    let body = CampaignsFundBody { amount_cents: 50_000, return_url: None };
    let preview = client.campaigns().fund("CAMPAIGN_ID", &body).dry_run(true).await?;
    println!("{preview:?}");
    Ok(())
}
```

### As a creator (personal token, `ca_cre_...`)

```rust
use clickambassador::models::CreatorPublicationsSubmitBody;
use clickambassador::Client;

#[tokio::main]
async fn main() -> Result<(), clickambassador::Error> {
    let client = Client::from_env()?;

    let balance = client.creator().balance().get().await?;
    println!("available: {} cents", balance.available_cents);

    // Submit a published clip so its views start earning.
    let clip = CreatorPublicationsSubmitBody {
        campaign_id: "CAMPAIGN_ID".into(),
        social_account_id: "ACCOUNT_ID".into(),
        url: "https://www.tiktok.com/@me/video/1".into(),
        ..Default::default()
    };
    let publication = client.creator().publications().submit(&clip).await?;
    println!("{}", publication.id);
    Ok(())
}
```

### Public marketplace (no credentials)

```rust
let client = clickambassador::Client::from_env()?; // works without a key
let open = client.public().campaigns().list(Default::default()).await?;
let creators = client.public().creators().list(Default::default()).await?;
```

Runnable versions: [`examples/business.rs`](examples/business.rs), [`examples/creator.rs`](examples/creator.rs),
[`examples/public.rs`](examples/public.rs) (`cargo run --example public`).

## How the surface is shaped

Methods follow the operation ids of the API (`GET /api/v1/operations` lists them): `campaigns.program.check` is
`client.campaigns().program().check(id)`, `creator.publications.submit` is `client.creator().publications().submit(..)`.
Path parameters are arguments, query parameters a `...Params` struct, the JSON body a `...Body` struct. Each method's
documentation names its operation id, the token kind and the scope it needs.

A method returns a `Request`. Await it, or set options first:

```rust
client.orders().place(&body)
    .idempotency_key("order-2026-0042")   // your own key instead of a generated one
    .dry_run(true)                         // only compiles on operations that support it
    .timeout(std::time::Duration::from_secs(10))
    .max_retries(0)
    .await?;
```

`{ "data": ... }` answers are unwrapped: you get the data. List answers keep `data`, `pagination` and their totals.

For an operation the typed surface does not cover (a newer API than this crate), use the id:

```rust
let body = client.request("campaigns.get").path_param("id", id).await?;   // serde_json::Value
```

### Blocking

```toml
clickambassador = { git = "https://github.com/clickambassador/clickambassador-rust", tag = "v0.1.0", features = ["blocking"] }
```

```rust
let me = client.me().get().send_blocking()?;
let all = client.campaigns().list(Default::default()).paginate().collect_blocking()?;
```

The same `Client`; the calls run on a small runtime the client owns. Do not use them inside async code.

## Authentication

`Client::from_env()` reads `CLICKAMBASSADOR_API_KEY` and `CLICKAMBASSADOR_BASE_URL` (default
`https://clickambassador.com`). An argument wins over the environment:

```rust
let client = Client::new("ca_org_...")?;
let client = Client::builder().api_key(key).base_url("https://clickambassador.com").max_retries(3).build()?;
```

An organization token (`ca_org_...`) acts as one member inside one organization and reaches the business operations;
a personal creator token (`ca_cre_...`) acts as one creator. Each operation needs a scope; `x:write` includes `x:read`.
`client.me().get()` tells you who the token is and what it may do. `conversions.report` also accepts a campaign's
conversion secret: `.api_key("cas_...")` on that request.

## Errors

Every failure is a `clickambassador::Error`. The API's `{ "error": { code, message, details } }` becomes one variant
per code, each holding an `ApiError` (`status`, `code`, `message`, `details`, `request_id`, `retry_after`):

| Variant | Status | Meaning |
| --- | --- | --- |
| `Unauthorized` | 401 | No token, or one that is unknown, revoked or expired |
| `Forbidden` | 403 | Missing scope, wrong audience, role too low, daily cap reached |
| `NotFound` | 404 | No such thing, or it belongs to someone else |
| `Invalid` | 422 | Input rejected; `details` lists `{ path, message }` per field |
| `Conflict` | 409 | The state machine refused, or an idempotency key was reused for a different request |
| `RateLimited` | 429 | Over 600 requests a minute (after the automatic retries) |
| `Unsupported` | 501 | The platform cannot do this |
| `Internal` | 500 | A fault on the API's side |

Plus `Transport` (no answer), `Decode` (unexpected answer), `Config` (the request could not be built) and `Api` (a code
this version does not know).

```rust
match client.campaigns().publish(id).await {
    Ok(campaign) => println!("live: {}", campaign.id),
    Err(clickambassador::Error::Invalid(e)) => for d in &e.details { println!("{}: {}", d.path, d.message) },
    Err(e) => return Err(e),
}
```

## Pagination

Every list has `.paginate()`, which yields rows across pages (`next().await?`, or `collect().await?` for all of them).
It starts from the request's `offset` or `page` and keeps its `limit`. Calling the method without `.paginate()` returns
one page with its `pagination` object.

## Idempotency and retries

Every mutating call carries an `Idempotency-Key`: yours if you set one, otherwise a fresh UUID. The API replays the
first result for 24 hours, so a retry never acts twice. Requests are retried (2 times by default, exponential backoff
with jitter, honouring `Retry-After`) on 429, 5xx except 501, and network errors, and only when the operation is
idempotent or carries a key. Each attempt has a 30 second timeout.

## Dry run

Operations that support it (`campaigns.publish`, `campaigns.fund`, `orders.place`, `creator.campaigns.join`,
`creator.invitations.accept`, `creator.publications.submit`, `creator.payouts.request`) have `.dry_run(true)`: the API
validates and answers as the real call would, changing nothing. On other operations the method does not exist.

## Money safety

Amounts are integer cents next to a currency. Operations that move money say so in their documentation, need the
`money:write` scope on top of their own, and count against the token's optional daily cap (a `Forbidden` error when it
is reached). Prefer a token with a cap, try a `dry_run` first where there is one, and set your own idempotency key for
anything you might repeat.

Fields that can be cleared are `Option<Option<T>>` in request bodies: `Some(None)` sends `null`, `None` leaves the
field alone. Enumerations are `String`s whose documentation lists the values, and fields with several shapes are
`serde_json::Value`, so a newer API never breaks deserialization.

## Versioning

Semantic versioning. Before 1.0 a minor version may change generated types when the API document changes.
`clickambassador::API_VERSION` is the API document version the crate was generated from; `clickambassador::VERSION` is
the crate's.

## Development

```sh
python3 scripts/generate.py     # regenerate src/generated and the test fixtures from openapi/openapi.json
./scripts/sync-spec.sh          # fetch the live document first
cargo fmt --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --all-features
```

Hand-written code (`src/client.rs`, `request.rs`, `error.rs`, `pagination.rs`) is never touched by the generator;
`src/generated/` is never edited by hand. A daily workflow (`sync-spec.yml`) regenerates from the live API document
and opens a pull request when something changed. That needs "Allow GitHub Actions to create and approve pull requests"
in the organization's and the repository's Actions settings; without it the workflow pushes the `sync-spec` branch and
prints the link to open the pull request by hand.

### Releasing (maintainers)

Push a `v*` tag that matches `Cargo.toml`. The release workflow packages the crate, attests its build provenance,
attaches it to a GitHub Release and publishes to crates.io when it can:

- With a token: add the repository secret `CARGO_REGISTRY_TOKEN` (crates.io → Account Settings → API Tokens, scope
  `publish-new` + `publish-update`). The first publish needs this.
- With Trusted Publishing (after the first publish): on crates.io open the crate → Settings → Trusted Publishing, add
  repository `clickambassador/clickambassador-rust`, workflow `release.yml`; then set the repository variable
  `CRATES_IO_TRUSTED_PUBLISHING` to `true` and delete the secret.

Without either, the publish step is skipped with a notice and the release still succeeds.

Verify a release artifact: `gh attestation verify clickambassador-0.1.0.crate --repo clickambassador/clickambassador-rust`.

## Links

- Developer hub: https://clickambassador.com/developers
- API reference: https://clickambassador.com/developers/api
- OpenAPI document: https://clickambassador.com/api/v1/openapi.json
- For agents: https://clickambassador.com/llms.txt and the MCP server at `https://clickambassador.com/api/mcp`
- Security: [SECURITY.md](SECURITY.md) · License: [MIT](LICENSE)

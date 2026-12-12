# Changelog

All notable changes to this crate. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
crate follows [Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-12

First release. Generated from the Click Ambassador API document version 1.0.0 (206 operations).

### Added

- `Client` with every API operation as a typed method, grouped by resource: business (organization token), creator
  (personal token) and the credential-free public marketplace reads.
- `Client::request(operation_id)` for any operation by id.
- Automatic `Idempotency-Key` on every mutating call; retries with backoff and jitter on 429, 5xx and network errors,
  honouring `Retry-After`.
- `Error` with one variant per API error code, carrying status, code, message, field details and the request id.
- `.paginate()` on every list; `.dry_run(true)` on the operations that support it.
- `blocking` feature: `.send_blocking()`, `.next_blocking()`, `.collect_blocking()`.

[0.1.0]: https://github.com/clickambassador/clickambassador-rust/releases/tag/v0.1.0

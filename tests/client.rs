//! The hand-written transport against a local stand-in for the API: what is sent, how failures map, when it retries.

use clickambassador::models::{BrandsUpdateBody, CampaignsFundBody, CampaignsListParams, PublicCampaignsListParams};
use clickambassador::{Client, Error};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

struct Seen {
    head: String,
    body: String,
}

impl Seen {
    fn header(&self, name: &str) -> Option<&str> {
        self.head
            .lines()
            .find_map(|l| l.split_once(": ").filter(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v))
    }
    fn line(&self) -> &str {
        self.head.lines().next().unwrap()
    }
}

/// Answers each connection with the next scripted `(status, extra headers, body)` and records what it was sent.
fn server(script: Vec<(u16, &'static str, String)>) -> (Client, Arc<Mutex<Vec<Seen>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for (status, headers, body) in script {
            let (mut stream, _) = listener.accept().unwrap();
            let mut raw = Vec::new();
            let mut buf = [0u8; 4096];
            let (head, body_start) = loop {
                let n = stream.read(&mut buf).unwrap();
                raw.extend_from_slice(&buf[..n]);
                if let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    break (String::from_utf8_lossy(&raw[..i]).into_owned(), i + 4);
                }
            };
            let length = head
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length: ")
                        .map(|v| v.parse::<usize>().unwrap())
                })
                .unwrap_or(0);
            while raw.len() < body_start + length {
                let n = stream.read(&mut buf).unwrap();
                raw.extend_from_slice(&buf[..n]);
            }
            log.lock().unwrap().push(Seen {
                head,
                body: String::from_utf8_lossy(&raw[body_start..]).into_owned(),
            });
            let answer = format!(
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n{headers}\r\n{body}",
                body.len()
            );
            stream.write_all(answer.as_bytes()).unwrap();
        }
    });
    let client = Client::builder().api_key("ca_org_test").base_url(url).build().unwrap();
    (client, seen)
}

fn example(kind: &str, id: &str) -> String {
    let all: serde_json::Value = serde_json::from_str(include_str!("fixtures/examples.json")).unwrap();
    all["full"][kind][id].to_string()
}

fn error(code: &str) -> String {
    format!(r#"{{"error":{{"code":"{code}","message":"no","details":[{{"path":"amountCents","message":"too small"}}]}}}}"#)
}

#[tokio::test]
async fn a_read_sends_token_agent_query_and_no_idempotency_key() {
    let (client, seen) = server(vec![(200, "", example("responses", "campaigns.list"))]);
    let params = CampaignsListParams {
        status: Some("active".into()),
        limit: Some(5),
        ..Default::default()
    };
    let page = client.campaigns().list(params).await.unwrap();
    assert_eq!(page.data.len(), 1);
    let seen = seen.lock().unwrap();
    assert_eq!(seen[0].line(), "GET /api/v1/campaigns?limit=5&status=active HTTP/1.1");
    assert_eq!(seen[0].header("authorization"), Some("Bearer ca_org_test"));
    assert_eq!(
        seen[0].header("user-agent"),
        Some(concat!("clickambassador-rust/", env!("CARGO_PKG_VERSION")))
    );
    assert_eq!(seen[0].header("idempotency-key"), None);
}

#[tokio::test]
async fn a_mutation_gets_a_key_and_dry_run_and_keeps_cents_integers() {
    let (client, seen) = server(vec![(200, "X-Dry-Run: true\r\n", example("responses", "campaigns.fund"))]);
    let body = CampaignsFundBody {
        amount_cents: 250_000,
        return_url: None,
    };
    client.campaigns().fund("c 1", &body).dry_run(true).await.unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen[0].line(), "POST /api/v1/campaigns/c%201/fund?dry_run=true HTTP/1.1");
    assert_eq!(seen[0].body, r#"{"amountCents":250000}"#);
    assert_eq!(seen[0].header("idempotency-key").unwrap().len(), 36);
}

#[tokio::test]
async fn null_clears_and_absent_leaves_alone() {
    let (client, seen) = server(vec![(200, "", example("responses", "brands.update"))]);
    let body = BrandsUpdateBody {
        name: "Acme".into(),
        website: Some(None),
        ..Default::default()
    };
    client.brands().update("b1", &body).idempotency_key("mine").await.unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen[0].body, r#"{"name":"Acme","website":null}"#);
    assert_eq!(seen[0].header("idempotency-key"), Some("mine"));
}

#[tokio::test]
async fn rate_limit_and_server_errors_are_retried_with_the_same_key() {
    let (client, seen) = server(vec![
        (429, "Retry-After: 0\r\n", error("rate_limited")),
        (503, "", "<html>bad gateway</html>".into()),
        (200, "", example("responses", "campaigns.fund")),
    ]);
    let body = CampaignsFundBody {
        amount_cents: 100,
        return_url: None,
    };
    client.campaigns().fund("c1", &body).await.unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 3);
    let key = seen[0].header("idempotency-key").unwrap();
    assert!(seen.iter().all(|s| s.header("idempotency-key") == Some(key)));
}

#[tokio::test]
async fn errors_map_by_code_and_are_not_retried() {
    let (client, seen) = server(vec![
        (422, "X-Request-Id: req_1\r\n", error("invalid")),
        (501, "", error("unsupported")),
    ]);
    let body = CampaignsFundBody {
        amount_cents: 1,
        return_url: None,
    };
    let err = client.campaigns().fund("c1", &body).await.unwrap_err();
    let Error::Invalid(api) = &err else { panic!("{err:?}") };
    assert_eq!(
        (api.status, api.code.as_str(), api.request_id.as_deref()),
        (422, "invalid", Some("req_1"))
    );
    assert_eq!(api.details[0].path, "amountCents");
    assert!(matches!(client.campaigns().get("c1").await.unwrap_err(), Error::Unsupported(_)));
    assert_eq!(seen.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn retries_stop_at_the_limit() {
    let (client, seen) = server(vec![(500, "", error("internal")), (500, "", error("internal"))]);
    let err = client.campaigns().get("c1").max_retries(1).await.unwrap_err();
    assert!(matches!(err, Error::Internal(_)));
    assert_eq!(seen.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn paginate_walks_offset_and_page_lists_to_the_end() {
    let page = |offset: i64, total: i64| {
        let mut v: serde_json::Value = serde_json::from_str(&example("responses", "campaigns.list")).unwrap();
        v["pagination"] = serde_json::json!({ "limit": 1, "offset": offset, "total": total });
        v.to_string()
    };
    let (client, seen) = server(vec![(200, "", page(0, 2)), (200, "", page(1, 2))]);
    let all = client
        .campaigns()
        .list(CampaignsListParams {
            limit: Some(1),
            ..Default::default()
        })
        .paginate()
        .collect()
        .await
        .unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(seen.lock().unwrap()[1].line(), "GET /api/v1/campaigns?limit=1&offset=1 HTTP/1.1");

    let page = |more: bool| {
        let mut v: serde_json::Value = serde_json::from_str(&example("responses", "public.campaigns.list")).unwrap();
        v["pagination"]["hasMore"] = more.into();
        v.to_string()
    };
    let (client, seen) = server(vec![(200, "", page(true)), (200, "", page(false))]);
    let mut cards = client.public().campaigns().list(PublicCampaignsListParams::default()).paginate();
    let mut count = 0;
    while cards.next().await.unwrap().is_some() {
        count += 1;
    }
    assert_eq!(count, 2);
    assert!(seen.lock().unwrap()[1].line().contains("page=2"));
}

#[tokio::test]
async fn request_by_operation_id_and_csv() {
    let (client, seen) = server(vec![(200, "", r#"{"data":{"id":"c1"}}"#.into()), (200, "", "day,views\n".into())]);
    let body = client.request("campaigns.get").path_param("id", "c1").await.unwrap();
    assert_eq!(body["data"]["id"], "c1");
    let csv = client.analytics().campaign().get_csv("c1", Default::default()).await.unwrap();
    assert_eq!(csv, "day,views\n");
    assert_eq!(seen.lock().unwrap()[1].header("accept"), Some("text/csv"));
    assert!(matches!(client.request("nope.nothing").await.unwrap_err(), Error::Config(_)));
    assert!(matches!(client.request("campaigns.get").await.unwrap_err(), Error::Config(_)));
}

#[cfg(feature = "blocking")]
#[test]
fn blocking_calls_work_without_a_runtime() {
    let (client, _) = server(vec![(200, "", example("responses", "campaigns.list"))]);
    assert_eq!(client.campaigns().list(Default::default()).send_blocking().unwrap().data.len(), 1);
}

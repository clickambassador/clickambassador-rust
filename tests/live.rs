//! The credential-free reads against the live API. Skipped (passes with a note) when the network is unreachable or
//! CLICKAMBASSADOR_SKIP_LIVE is set.

use clickambassador::{Client, Error};

#[tokio::test]
async fn public_reads_and_the_unauthorized_shape() {
    if std::env::var_os("CLICKAMBASSADOR_SKIP_LIVE").is_some() {
        return eprintln!("skipped: CLICKAMBASSADOR_SKIP_LIVE is set");
    }
    let client = Client::builder()
        .base_url("https://clickambassador.com")
        .api_key("")
        .build()
        .unwrap();
    let operations = match client.operations().list(Default::default()).await {
        Err(Error::Transport(e)) => return eprintln!("skipped: offline ({e})"),
        other => other.unwrap(),
    };
    // The live API may have grown since this crate was generated; it must not have lost anything.
    for known in clickambassador::OPERATIONS {
        assert!(
            operations.iter().any(|op| op.id == known.id),
            "{} is gone from the live API",
            known.id
        );
    }
    client.public().campaigns().list(Default::default()).await.unwrap();
    client.public().categories().list().await.unwrap();
    client.public().levels().list().await.unwrap();
    client.public().industries().list().await.unwrap();
    client.public().companies().list(Default::default()).await.unwrap();
    client.public().creators().list(Default::default()).await.unwrap();

    let err = client.me().get().await.unwrap_err();
    assert!(matches!(&err, Error::Unauthorized(e) if e.status == 401), "{err:?}");
}

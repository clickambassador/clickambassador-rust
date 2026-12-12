//! Acting as a creator: needs a personal creator token (ca_cre_...) in CLICKAMBASSADOR_API_KEY. Reads only.
//!
//!     CLICKAMBASSADOR_API_KEY=ca_cre_... cargo run --example creator

use clickambassador::Client;

#[tokio::main]
async fn main() -> Result<(), clickambassador::Error> {
    let client = Client::from_env()?;

    let balance = client.creator().balance().get().await?;
    println!(
        "available to withdraw: {} cents; pending: {} cents",
        balance.available_cents, balance.pending_cents
    );

    let campaigns = client.creator().campaigns().list(Default::default()).await?;
    println!("campaigns joined (first page): {}", campaigns.data.len());

    let recommended = client.marketplace().recommendations().list().await?;
    println!("recommended campaigns: {}", recommended.len());
    Ok(())
}

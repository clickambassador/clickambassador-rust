//! The public marketplace, without credentials: open campaigns and creator categories.
//!
//!     cargo run --example public

use clickambassador::models::PublicCampaignsListParams;
use clickambassador::Client;

#[tokio::main]
async fn main() -> Result<(), clickambassador::Error> {
    let client = Client::from_env()?;

    let params = PublicCampaignsListParams {
        type_: Some("clipping".into()),
        ..Default::default()
    };
    let page = client.public().campaigns().list(params).await?;
    println!("{} open clipping campaigns on the first page", page.data.len());
    for campaign in &page.data {
        println!("  {} by {} ({})", campaign.name, campaign.org_name, campaign.id);
    }

    let categories = client.public().categories().list().await?;
    println!("{} creator categories", categories.len());
    Ok(())
}

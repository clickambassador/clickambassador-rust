//! Acting as a business: needs an organization token (ca_org_...) in CLICKAMBASSADOR_API_KEY.
//! Reads only, plus one dry run that changes nothing.
//!
//!     CLICKAMBASSADOR_API_KEY=ca_org_... cargo run --example business

use clickambassador::models::{CampaignsFundBody, CampaignsListParams};
use clickambassador::{Client, Error};

#[tokio::main]
async fn main() -> Result<(), Error> {
    let client = Client::from_env()?;

    let me = client.me().get().await?;
    println!("token acts as {} for {:?}", me.audience, me.organization.map(|o| o.name));

    // Every campaign, however many pages.
    let mut campaigns = client.campaigns().list(CampaignsListParams::default()).paginate();
    let mut first = None;
    while let Some(campaign) = campaigns.next().await? {
        println!(
            "{} [{}] spent {} of {} cents",
            campaign.name, campaign.status, campaign.spend_cents, campaign.budget_cents
        );
        first.get_or_insert(campaign.id);
    }

    // What would adding 100.00 to the first campaign's budget do? dry_run moves no money.
    if let Some(id) = first {
        let body = CampaignsFundBody {
            amount_cents: 10_000,
            return_url: None,
        };
        match client.campaigns().fund(&id, &body).dry_run(true).await {
            Ok(answer) => println!("funding would answer: {answer:?}"),
            Err(Error::Forbidden(e)) => println!("this token may not move money: {}", e.message),
            Err(Error::Invalid(e)) => println!("not fundable: {e}"),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

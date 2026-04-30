use crate::output::print_json;
use anyhow::Result;
use linear_api::LinearClient;

pub async fn run(client: &LinearClient) -> Result<()> {
    let user = client.viewer().await?;
    print_json(&user)?;
    Ok(())
}

mod bootstrap;

use std::path::PathBuf;

use reqwest::Client;
use reqwest_middleware::{ClientBuilder};
use http_cache_reqwest::{Cache, CacheMode, CACacheManager, HttpCache, HttpCacheOptions};
use anyhow::Result;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let client = ClientBuilder::new(Client::new())
        .with(Cache(HttpCache {
          mode: CacheMode::Default,
          manager: CACacheManager::new(PathBuf::from(".cache"), false),
          options: HttpCacheOptions::default(),
        }))
        .build();

    let schema_contents = client
        .get("https://json-schema.org/draft/2019-09/schema")
        .send()
        .await?
        .text()
        .await?;

    let schema: bootstrap::Schema = serde_json::from_str(&schema_contents)?;

    println!("{schema:#?}");
    
    Ok(())
}
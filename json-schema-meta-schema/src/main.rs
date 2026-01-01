mod bootstrap;
mod codegen;

use std::path::PathBuf;
use std::fs;

use reqwest::Client;
use reqwest_middleware::{ClientBuilder, ClientWithMiddleware};
use http_cache_reqwest::{Cache, CacheMode, CACacheManager, HttpCache, HttpCacheOptions};
use anyhow::{Result, Context};
use bootstrap::{Schema, ObjectSchema};
use indexmap::IndexMap;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let client = ClientBuilder::new(Client::new())
        .with(Cache(HttpCache {
          mode: CacheMode::Default,
          manager: CACacheManager::new(PathBuf::from(".cache"), false),
          options: HttpCacheOptions::default(),
        }))
        .build();

    let base_url = "https://json-schema.org/draft/2019-09/";

    // Fetch the main schema
    println!("Fetching main schema...");
    let main_schema = fetch_schema(&client, &format!("{}schema", base_url)).await?;

    // Extract the $ref URLs from allOf
    let refs_to_fetch = if let Schema::Object(obj) = &main_schema {
        obj.all_of.as_ref()
            .map(|schemas| {
                schemas.iter()
                    .filter_map(|s| {
                        if let Schema::Object(o) = s {
                            o.r#ref.clone()
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    } else {
        vec![]
    };

    println!("Found {} vocabulary schemas to fetch\n", refs_to_fetch.len());

    // Fetch all vocabulary schemas and collect their properties and $defs
    let mut all_properties: IndexMap<String, Schema> = IndexMap::new();
    let mut all_defs: IndexMap<String, Schema> = IndexMap::new();

    for ref_url in refs_to_fetch {
        let full_url = format!("{}{}", base_url, ref_url);
        println!("Fetching: {}", full_url);

        let vocab_schema = fetch_schema(&client, &full_url).await?;

        if let Schema::Object(obj) = vocab_schema {
            if let Some(properties) = obj.properties {
                println!("  Found {} properties", properties.len());
                all_properties.extend(properties);
            }
            if let Some(defs) = obj.defs {
                println!("  Found {} $defs", defs.len());
                all_defs.extend(defs);
            }
        }
    }

    // Also add properties and $defs from the main schema
    if let Schema::Object(obj) = &main_schema {
        if let Some(properties) = &obj.properties {
            println!("\nAdding {} properties from main schema", properties.len());
            all_properties.extend(properties.clone());
        }
        if let Some(defs) = &obj.defs {
            println!("Adding {} $defs from main schema", defs.len());
            all_defs.extend(defs.clone());
        }
    }

    println!("\n=== Total Properties: {} ===", all_properties.len());
    println!("=== Total $defs: {} ===\n", all_defs.len());

    // Generate the Rust type definitions
    generate_types(&all_properties, &all_defs)?;

    Ok(())
}

async fn fetch_schema(client: &ClientWithMiddleware, url: &str) -> Result<Schema> {
    let contents = client
        .get(url)
        .send()
        .await
        .context(format!("Failed to fetch {}", url))?
        .text()
        .await?;

    serde_json::from_str(&contents)
        .context(format!("Failed to parse schema from {}", url))
}

fn generate_types(properties: &IndexMap<String, Schema>, defs: &IndexMap<String, Schema>) -> Result<()> {
    println!("Generating Rust type definitions...\n");

    let generated_code = codegen::generate_rust_code(properties, defs)?;

    let output_path = "src/generated.rs";
    fs::write(output_path, &generated_code)
        .context(format!("Failed to write generated code to {}", output_path))?;

    println!("✓ Generated type definitions written to {}", output_path);
    println!("  {} lines of code", generated_code.lines().count());

    Ok(())
}
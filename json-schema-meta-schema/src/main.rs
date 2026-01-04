use std::str::FromStr;

use anyhow::Result;

mod bootstrap;
use bootstrap::*;

mod resolver;
use resolver::{FsLoader, Resolver, SchemaLocation};

use crate::resolver::DocumentLoader;

struct Loader {
    client: reqwest::blocking::Client,
}

impl DocumentLoader for Loader {
    fn load(&self, uri: &url::Url) -> Result<String> {
        if uri.scheme() == "file" {
            return FsLoader::default().load(uri);
        }

        Ok(self.client.get(uri.to_owned()).send()?.text()?)
    }
}

fn main() -> Result<()> {
    let mut r = Resolver::new(Loader {
        client: reqwest::blocking::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(5))
            .build()?,
    });

    // You can pass a file path or a full URI string.
    let root_resource =
        r.resolve_session_from("https://json-schema.org/draft/2019-09/schema")?;

    println!("Root schema resource: {root_resource}");
    println!("Discovered {} schema resources", r.resources.len());

    for (url, schema) in &r.resources {
        println!(" - {url}");
        println!("   pointers indexed: {}", schema.pointers.len());
        println!("   anchors indexed: {}", schema.anchors.len());
        println!("   refs found: {}", schema.refs.len());
    }
    
    // Example: resolve an in-document pointer ref
    let from = SchemaLocation {
        resource: root_resource.clone(),
        pointer: "#".to_string(),
    };

    // let (dest_loc, _dest_schema) = r.resolve_ref(&from, "#/$defs/something")?;
    // println!(
    //     "Resolved destination: {}{}",
    //     dest_loc.resource, dest_loc.pointer
    // );

    Ok(())
}

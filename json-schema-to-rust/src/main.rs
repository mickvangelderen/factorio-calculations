mod schema;
mod draft_2019_09;
use anyhow::Result;

use schema::RootSchema;

fn main() -> Result<()> {
    let contents = std::fs::read_to_string("factorio-data-raw-json-schema.full.json")?;
    let root: RootSchema = serde_json::from_str(&contents)?;
    
    let property_names = root.properties.as_ref().map(|properties| properties.keys().cloned().collect::<Vec<_>>().join(", ")).unwrap_or_default();
    println!("{}", property_names);

    Ok(())
}

use std::{collections::{BTreeSet, HashSet}, rc::Rc};
use anyhow::Result;
// Generated from JSON Schema meta-schema Draft 2019-09
// https://json-schema.org/draft/2019-09/schema

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

mod bootstrap;
pub mod constraints;
use bootstrap::*;

// struct File {
//     anchor_to_schema: IndexMap<String, Schema>,
//     ref_to_schema: IndexMap<String, Schema>,
// }

// impl Document {
//     pub fn new(root: Schema) -> {

//     }
// }

fn collect(anchor_to_schema: &mut IndexMap<String, Schema>, ref_to_schema: &mut IndexMap<String, Schema>, path: String, node: &Schema) {
    ref_to_schema.insert(path.clone(), Rc::clone(node));
    match &**node {
        SchemaInner::Bool(value) => {},
        SchemaInner::Object(schema) => {
            if let Some(properties) = schema.properties.as_ref() {
                for (key, schema) in properties {
                    collect(anchor_to_schema, ref_to_schema, format!("{path}/properties/{key}"), schema);
                }
            }

            if let Some(defs) = schema.defs.as_ref() {
                for (key, schema) in defs {
                    collect(anchor_to_schema, ref_to_schema, format!("{path}/$defs/{key}"), schema);
                }
            }

            if let Some(defs) = schema.definitions.as_ref() {
                for (key, schema) in defs {
                    collect(anchor_to_schema, ref_to_schema, format!("{path}/definitions/{key}"), schema);
                }
            }

            if let Some(defs) = schema.dependencies.as_ref() {
                for (key, dep) in defs {
                    match dep {
                        Dependency::Schema(schema) => {
                            collect(anchor_to_schema, ref_to_schema, format!("{path}/$defs/{key}"), schema);
                        },
                        Dependency::StringArray(items) => todo!("handle {items:?}"),
                    }
                }
            }

            if let Some(all_of) = schema.all_of.as_ref() {
                for (index, schema) in all_of.iter().enumerate() {
                    collect(anchor_to_schema, ref_to_schema, format!("{path}/allOf/{index}"), schema);
                }
            }

            if let Some(any_of) = schema.any_of.as_ref() {
                for (index, schema) in any_of.iter().enumerate() {
                    collect(anchor_to_schema, ref_to_schema, format!("{path}/anyOf/{index}"), schema);
                }
            }

            if let Some(one_of) = schema.one_of.as_ref() {
                for (index, schema) in one_of.iter().enumerate() {
                    collect(anchor_to_schema, ref_to_schema, format!("{path}/oneOf/{index}"), schema);
                }
            }
        },
    }
}


fn main() -> Result<()> {
    let contents = std::fs::read_to_string("json-schema-to-rust/factorio-data-raw-json-schema.full.json")?;
    let root: Schema = serde_json::from_str(&contents)?;

    let mut anchor_to_schema: IndexMap<String, Schema> = Default::default();
    let mut ref_to_schema: IndexMap<String, Schema> = Default::default();
    
    collect(&mut anchor_to_schema, &mut ref_to_schema, "#".to_owned(), &root);
    
    println!("{:#?}", anchor_to_schema.keys());
    println!("{:#?}", ref_to_schema.keys());
    
    Ok(())
}

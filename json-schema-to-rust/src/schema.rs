use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// Root of the schema file (Factorio Data.raw schema).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootSchema {
    /// JSON Schema meta-schema URI
    #[serde(rename = "$schema")]
    pub schema: Option<String>,

    pub title: Option<String>,

    /// Top-level "type" (usually "object" here)
    pub r#type: Option<SchemaType>,

    /// Top-level properties: "accumulator", "achievement", ...
    pub properties: Option<HashMap<String, Schema>>,

    /// JSON Schema definitions (Factorio prototype/type defs)
    pub definitions: Option<HashMap<String, Schema>>,

    /// Allow unknown top-level keys without failing
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

/// A JSON Schema node.
///
/// This is intentionally permissive: it covers the keywords your schema uses,
/// and captures everything else in `extra`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schema {
    /// Common JSON Schema meta fields
    #[serde(rename = "$id")]
    pub id: Option<String>,

    pub r#ref: Option<String>,

    pub title: Option<String>,
    pub description: Option<String>,

    /// The schema "type" keyword can be a string or an array of strings.
    pub r#type: Option<SchemaType>,

    /// Object validation
    pub properties: Option<HashMap<String, Schema>>,
    pub required: Option<Vec<String>>,

    /// `additionalProperties` can be a boolean OR a schema.
    pub additional_properties: Option<AdditionalProperties>,

    /// Some places use `propertyNames`
    pub property_names: Option<Box<Schema>>,

    /// Array validation
    pub items: Option<Items>,

    pub min_items: Option<u64>,

    pub max_items: Option<u64>,

    /// Composition keywords
    pub any_of: Option<Vec<Schema>>,

    pub one_of: Option<Vec<Schema>>,

    pub all_of: Option<Vec<Schema>>,

    /// Const keyword (used heavily for discriminators like `"type": { "const": "..." }`)
    pub r#const: Option<Value>,

    /// Some schemas include enum (not shown in snippets, but common)
    pub r#enum: Option<Vec<Value>>,

    /// Numeric/string constraints (optional but harmless)
    pub minimum: Option<f64>,
    pub maximum: Option<f64>,
    pub min_length: Option<u64>,
    pub max_length: Option<u64>,
    pub pattern: Option<String>,

    /// Capture any other keywords without breaking deserialization.
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

/// `"type"` in JSON Schema can be `"string"` or `["string","null"]`, etc.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SchemaType {
    Single(String),
    Multiple(Vec<String>),
}

/// `additionalProperties` can be a schema or boolean.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AdditionalProperties {
    Bool(bool),
    Schema(Box<Schema>),
}

/// `"items"` can be a schema (single) or an array (tuple validation).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Items {
    Single(Box<Schema>),
    Tuple(Vec<Schema>),
}

use std::rc::Rc;

/// Hand-written definitions to bootstrap parsing the json schema meta schemas.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

pub type Schema = Rc<SchemaInner>;

/// A JSON Schema (Draft 2019-09) is either a boolean schema or an object schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SchemaInner {
    Bool(bool),
    Object(ObjectSchema),
}

/// Retained legacy `dependencies`: value is schema OR stringArray.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Dependency {
    Schema(Schema),
    StringArray(Vec<String>),
}

/// `items`: schema OR schemaArray.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Items {
    Schema(Schema),
    SchemaArray(Vec<Schema>),
}

/// simpleTypes for the `type` keyword.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SimpleType {
    Array,
    Boolean,
    Integer,
    Null,
    Number,
    Object,
    String,
}

/// `type`: either a single simple type or an array of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TypeKeyword {
    Single(SimpleType),
    Multiple(Vec<SimpleType>),
}

/// Object-form schema keywords (core + applicator + validation + meta-data + format + content),
/// plus the top-level schema’s retained legacy `definitions` + `dependencies`.
///
/// IMPORTANT:
/// - keywords with meta-schema defaults are kept as `Option<_>`
/// - use getters (for scalars) or iterator getters (for map defaults `{}`) to obtain effective defaults
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ObjectSchema {
    // ======================
    // Core vocabulary
    // ======================

    #[serde(rename = "$id", skip_serializing_if = "Option::is_none")]
    pub schema_id: Option<String>,

    #[serde(rename = "$schema", skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,

    #[serde(rename = "$anchor", skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,

    #[serde(rename = "$ref", skip_serializing_if = "Option::is_none")]
    pub r#ref: Option<String>,

    #[serde(rename = "$recursiveRef", skip_serializing_if = "Option::is_none")]
    pub recursive_ref: Option<String>,

    /// Meta-schema default is `false`; keep presence distinct.
    /// (Meta-schema also constrains present values to `const: true`, not encoded at type-level.)
    #[serde(rename = "$recursiveAnchor", skip_serializing_if = "Option::is_none")]
    pub recursive_anchor: Option<bool>,

    /// Meta-schema default is `{}`; keep presence distinct.
    #[serde(rename = "$vocabulary", skip_serializing_if = "Option::is_none")]
    pub vocabulary: Option<IndexMap<String, bool>>,

    #[serde(rename = "$comment", skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,

    /// Meta-schema default is `{}`; keep presence distinct.
    #[serde(rename = "$defs", skip_serializing_if = "Option::is_none")]
    pub defs: Option<IndexMap<String, Schema>>,

    // ======================
    // Top-level retained legacy keywords (main meta-schema)
    // ======================

    /// Retained legacy keyword (meta-schema default `{}`); keep presence distinct.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub definitions: Option<IndexMap<String, Schema>>,

    /// Retained legacy keyword; keep presence distinct.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dependencies: Option<IndexMap<String, Dependency>>,

    // ======================
    // Applicator vocabulary
    // ======================

    #[serde(skip_serializing_if = "Option::is_none")]
    pub all_of: Option<Vec<Schema>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub any_of: Option<Vec<Schema>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub one_of: Option<Vec<Schema>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub not: Option<Box<Schema>>,

    // conditional
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#if: Option<Box<Schema>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then: Option<Box<Schema>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#else: Option<Box<Schema>>,

    // object applicators
    /// Meta-schema default `{}`; keep presence distinct.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<IndexMap<String, Schema>>,

    /// Meta-schema default `{}`; keep presence distinct.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern_properties: Option<IndexMap<String, Schema>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub additional_properties: Option<Box<Schema>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub unevaluated_properties: Option<Box<Schema>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub property_names: Option<Box<Schema>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub dependent_schemas: Option<IndexMap<String, Schema>>,

    // array applicators
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<Items>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub additional_items: Option<Box<Schema>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub contains: Option<Box<Schema>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub unevaluated_items: Option<Box<Schema>>,

    // ======================
    // Validation vocabulary
    // ======================

    // numeric
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multiple_of: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maximum: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclusive_maximum: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minimum: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclusive_minimum: Option<f64>,

    // strings
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_length: Option<u64>,
    /// Meta-schema default 0; keep presence distinct.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_length: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,

    // arrays
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_items: Option<u64>,
    /// Meta-schema default 0; keep presence distinct.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_items: Option<u64>,
    /// Meta-schema default false; keep presence distinct.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unique_items: Option<bool>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_contains: Option<u64>,
    /// Meta-schema default 1; keep presence distinct.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_contains: Option<u64>,

    // objects
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_properties: Option<u64>,
    /// Meta-schema default 0; keep presence distinct.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_properties: Option<u64>,

    /// Meta-schema default []; keep presence distinct.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<Vec<String>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub dependent_required: Option<IndexMap<String, Vec<String>>>,

    // generic instance constraints
    /// `const` can be any JSON value; rust keyword escaped as `r#const`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#const: Option<serde_json::Value>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#enum: Option<Vec<serde_json::Value>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<TypeKeyword>,

    // ======================
    // Meta-data vocabulary
    // ======================

    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    /// `default` can be any JSON value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<serde_json::Value>,

    /// Meta-schema defaults false; keep presence distinct.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deprecated: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_only: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub write_only: Option<bool>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub examples: Option<Vec<serde_json::Value>>,

    // ======================
    // Format vocabulary
    // ======================

    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,

    // ======================
    // Content vocabulary
    // ======================

    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_media_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_encoding: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_schema: Option<Box<Schema>>,

    // ======================
    // Extra / unknown keywords
    // ======================

    /// Allow additional properties (extras) everywhere, preserving order.
    #[serde(flatten, default)]
    pub extra: IndexMap<String, serde_json::Value>,
}

impl ObjectSchema {
    // ======================
    // Scalar effective getters (apply meta-schema defaults)
    // ======================

    /// Meta-schema default: false
    pub fn recursive_anchor(&self) -> bool {
        self.recursive_anchor.unwrap_or(false)
    }

    /// Meta-schema default: 0
    pub fn min_length(&self) -> u64 {
        self.min_length.unwrap_or(0)
    }

    /// Meta-schema default: 0
    pub fn min_items(&self) -> u64 {
        self.min_items.unwrap_or(0)
    }

    /// Meta-schema default: false
    pub fn unique_items(&self) -> bool {
        self.unique_items.unwrap_or(false)
    }

    /// Meta-schema default: 1
    pub fn min_contains(&self) -> u64 {
        self.min_contains.unwrap_or(1)
    }

    /// Meta-schema default: 0
    pub fn min_properties(&self) -> u64 {
        self.min_properties.unwrap_or(0)
    }

    /// Meta-schema default: []
    pub fn required(&self) -> &[String] {
        self.required.as_deref().unwrap_or(&[])
    }

    /// Meta-schema default: false
    pub fn deprecated(&self) -> bool {
        self.deprecated.unwrap_or(false)
    }

    /// Meta-schema default: false
    pub fn read_only(&self) -> bool {
        self.read_only.unwrap_or(false)
    }

    /// Meta-schema default: false
    pub fn write_only(&self) -> bool {
        self.write_only.unwrap_or(false)
    }

    pub fn vocabulary_iter(&self) -> impl Iterator<Item = (&String, &bool)> {
        self.vocabulary.as_ref().into_iter().flat_map(|m| m.iter())
    }

    pub fn defs_iter(&self) -> impl Iterator<Item = (&String, &Schema)> {
        self.defs.as_ref().into_iter().flat_map(|m| m.iter())
    }

    pub fn definitions_iter(&self) -> impl Iterator<Item = (&String, &Schema)> {
        self.definitions.as_ref().into_iter().flat_map(|m| m.iter())
    }

    pub fn dependencies_iter(&self) -> impl Iterator<Item = (&String, &Dependency)> {
        self.dependencies.as_ref().into_iter().flat_map(|m| m.iter())
    }

    pub fn properties_iter(&self) -> impl Iterator<Item = (&String, &Schema)> {
        self.properties.as_ref().into_iter().flat_map(|m| m.iter())
    }

    pub fn pattern_properties_iter(&self) -> impl Iterator<Item = (&String, &Schema)> {
        self.pattern_properties
            .as_ref()
            .into_iter()
            .flat_map(|m| m.iter())
    }

    pub fn dependent_schemas_iter(&self) -> impl Iterator<Item = (&String, &Schema)> {
        self.dependent_schemas
            .as_ref()
            .into_iter()
            .flat_map(|m| m.iter())
    }

    pub fn dependent_required_iter(&self) -> impl Iterator<Item = (&String, &Vec<String>)> {
        self.dependent_required
            .as_ref()
            .into_iter()
            .flat_map(|m| m.iter())
    }
}

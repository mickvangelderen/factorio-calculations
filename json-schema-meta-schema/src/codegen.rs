use crate::bootstrap::{Schema, ObjectSchema, SimpleType, TypeKeyword};
use indexmap::IndexMap;
use anyhow::Result;

pub fn generate_rust_code(properties: &IndexMap<String, Schema>, defs: &IndexMap<String, Schema>) -> Result<String> {
    let mut output = String::new();

    // File header
    output.push_str("// Generated from JSON Schema meta-schema Draft 2019-09\n");
    output.push_str("// https://json-schema.org/draft/2019-09/schema\n");
    output.push_str("\n");
    output.push_str("use indexmap::IndexMap;\n");
    output.push_str("use serde::{Deserialize, Serialize};\n");
    output.push_str("\n");

    // Generate types from $defs first
    generate_defs_types(&mut output, defs)?;

    // Generate helper enums (for special cases like Items, TypeKeyword, Dependency)
    generate_helper_types(&mut output);

    // Generate main schema enum
    output.push_str("/// A JSON Schema (Draft 2019-09) is either a boolean schema or an object schema.\n");
    output.push_str("#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]\n");
    output.push_str("#[serde(untagged)]\n");
    output.push_str("pub enum Schema {\n");
    output.push_str("    Bool(bool),\n");
    output.push_str("    Object(ObjectSchema),\n");
    output.push_str("}\n\n");

    // Generate the main ObjectSchema struct - now generic
    generate_object_schema_generic(&mut output, properties)?;

    Ok(output)
}

fn generate_defs_types(output: &mut String, defs: &IndexMap<String, Schema>) -> Result<()> {
    for (name, schema) in defs {
        let type_name = to_pascal_case(name);

        match schema {
            Schema::Bool(_) => {
                // Skip boolean schemas for now
                continue;
            }
            Schema::Object(obj) => {
                // Check if this is an enum (has `enum` keyword)
                if let Some(enum_values) = &obj.r#enum {
                    generate_enum_from_values(output, &type_name, enum_values)?;
                }
                // Check if this is just a type alias (single type field)
                else if obj.r#type.is_some() && obj.properties.is_none() {
                    // This is a simple type alias - we can represent this in Rust with a type alias or newtype
                    // For now, skip it and handle inline
                    continue;
                }
                // Otherwise it's a complex type - skip for now
                else {
                    continue;
                }
            }
        }
    }

    Ok(())
}

fn generate_enum_from_values(output: &mut String, type_name: &str, enum_values: &[serde_json::Value]) -> Result<()> {
    output.push_str(&format!("/// Generated from $defs/{}\n", type_name));
    output.push_str("#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]\n");
    output.push_str("#[serde(rename_all = \"lowercase\")]\n");
    output.push_str(&format!("pub enum {} {{\n", type_name));

    for value in enum_values {
        if let Some(string_val) = value.as_str() {
            let variant_name = to_pascal_case(string_val);
            output.push_str(&format!("    {},\n", variant_name));
        }
    }

    output.push_str("}\n\n");
    Ok(())
}

fn to_pascal_case(s: &str) -> String {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
            }
        })
        .collect()
}

fn generate_helper_types(output: &mut String) {
    // Dependency enum (for legacy dependencies keyword)
    output.push_str("/// Retained legacy `dependencies`: value is schema OR stringArray.\n");
    output.push_str("#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]\n");
    output.push_str("#[serde(untagged)]\n");
    output.push_str("pub enum Dependency {\n");
    output.push_str("    Schema(Schema),\n");
    output.push_str("    StringArray(Vec<String>),\n");
    output.push_str("}\n\n");

    // Items enum
    output.push_str("/// `items`: schema OR schemaArray.\n");
    output.push_str("#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]\n");
    output.push_str("#[serde(untagged)]\n");
    output.push_str("pub enum Items {\n");
    output.push_str("    Schema(Box<Schema>),\n");
    output.push_str("    SchemaArray(Vec<Schema>),\n");
    output.push_str("}\n\n");

    // TypeKeyword enum - uses Simpletypes generated from $defs
    output.push_str("/// `type`: either a single simple type or an array of them.\n");
    output.push_str("#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]\n");
    output.push_str("#[serde(untagged)]\n");
    output.push_str("pub enum TypeKeyword {\n");
    output.push_str("    Single(Simpletypes),\n");
    output.push_str("    Multiple(Vec<Simpletypes>),\n");
    output.push_str("}\n\n");
}

fn generate_object_schema_generic(output: &mut String, properties: &IndexMap<String, Schema>) -> Result<()> {
    output.push_str("/// Object-form schema with all JSON Schema Draft 2019-09 keywords.\n");
    output.push_str("#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]\n");
    output.push_str("#[serde(rename_all = \"camelCase\")]\n");
    output.push_str("pub struct ObjectSchema {\n");

    // Simply iterate through all properties in order
    for (name, schema) in properties {
        let prop_def = PropertyDef::from_schema(name, schema);
        emit_field(output, name, &prop_def);
    }

    // Extra/unknown keywords
    output.push_str("    /// Allow additional properties (extras) everywhere, preserving order.\n");
    output.push_str("    #[serde(flatten, default)]\n");
    output.push_str("    pub extra: IndexMap<String, serde_json::Value>,\n");

    output.push_str("}\n");

    Ok(())
}

#[derive(Debug)]
struct PropertyDef {
    rust_type: String,
    has_default: bool,
    default_value: Option<String>,
}

impl PropertyDef {
    fn from_schema(name: &str, schema: &Schema) -> Self {
        let Schema::Object(obj) = schema else {
            return Self {
                rust_type: "serde_json::Value".to_string(),
                has_default: false,
                default_value: None,
            };
        };

        // Determine the Rust type based on the schema
        let rust_type = determine_rust_type(name, obj);
        let has_default = obj.default.is_some();
        let default_value = obj.default.as_ref().map(|v| format!("{}", v));

        Self {
            rust_type,
            has_default,
            default_value,
        }
    }
}

fn determine_rust_type(name: &str, schema: &ObjectSchema) -> String {
    // Priority 1: $ref - extract type name from reference
    if let Some(ref_val) = &schema.r#ref {
        return resolve_ref_type(ref_val);
    }

    // Priority 2: $recursiveRef - schema reference (may need Box)
    if schema.recursive_ref.is_some() {
        // Properties that create cycles need Box<Schema>
        let needs_box = matches!(name,
            "additionalItems" | "unevaluatedItems" | "contains" |
            "additionalProperties" | "unevaluatedProperties" | "propertyNames" |
            "if" | "then" | "else" | "not" | "contentSchema"
        );
        return if needs_box {
            "Box<Schema>".to_string()
        } else {
            "Schema".to_string()
        };
    }

    // Priority 3: anyOf - detect and generate helper enum types
    if let Some(any_of_schemas) = &schema.any_of {
        return detect_any_of_pattern(name, any_of_schemas);
    }

    // Priority 4: Simple type keyword
    if let Some(type_kw) = &schema.r#type {
        return type_keyword_to_rust(type_kw, schema);
    }

    // Priority 5: enum/const - always JSON value
    if schema.r#enum.is_some() || schema.r#const.is_some() {
        return "serde_json::Value".to_string();
    }

    // Fallback: untyped JSON value
    "serde_json::Value".to_string()
}

fn resolve_ref_type(ref_val: &str) -> String {
    // Extract type name from $ref
    if let Some(def_name) = ref_val.strip_prefix("#/$defs/") {
        // Convert $defs reference to PascalCase type name
        return to_pascal_case(def_name);
    }

    // Handle other ref patterns (if needed)
    // For now, fallback to generic value
    "serde_json::Value".to_string()
}

fn detect_any_of_pattern(name: &str, any_of_schemas: &[Schema]) -> String {
    // Detect common anyOf patterns and generate appropriate enum types
    // For now, use hardcoded pattern detection for known cases
    // TODO: Make this generic by analyzing the anyOf variants
    match name {
        "items" => "Items".to_string(),
        "type" => "TypeKeyword".to_string(),
        "dependencies" => "Dependency".to_string(), // value can be schema or stringArray
        _ => "serde_json::Value".to_string(),
    }
}

fn type_keyword_to_rust(type_kw: &TypeKeyword, schema: &ObjectSchema) -> String {
    match type_kw {
        TypeKeyword::Single(simple_type) => match simple_type {
            SimpleType::String => "String".to_string(),
            SimpleType::Boolean => "bool".to_string(),
            SimpleType::Number => "f64".to_string(),
            SimpleType::Integer => "u64".to_string(),
            SimpleType::Array => {
                // Check if items schema specifies the element type
                // For now, generic Vec
                "Vec<serde_json::Value>".to_string()
            },
            SimpleType::Object => {
                // Determine map type from additionalProperties
                if let Some(additional_props) = &schema.additional_properties {
                    // Infer value type from additionalProperties
                    infer_map_type(additional_props)
                } else {
                    "IndexMap<String, serde_json::Value>".to_string()
                }
            },
            _ => "serde_json::Value".to_string(),
        },
        TypeKeyword::Multiple(_) => {
            // Union types aren't directly representable in Rust
            "serde_json::Value".to_string()
        },
    }
}

fn infer_map_type(additional_props_schema: &Schema) -> String {
    match additional_props_schema {
        Schema::Bool(_) => "IndexMap<String, serde_json::Value>".to_string(),
        Schema::Object(obj) => {
            // Check what the value type is
            if obj.recursive_ref.is_some() {
                "IndexMap<String, Schema>".to_string()
            } else if let Some(type_kw) = &obj.r#type {
                match type_kw {
                    TypeKeyword::Single(SimpleType::Boolean) => "IndexMap<String, bool>".to_string(),
                    TypeKeyword::Single(SimpleType::String) => "IndexMap<String, String>".to_string(),
                    _ => "IndexMap<String, serde_json::Value>".to_string(),
                }
            } else {
                "IndexMap<String, serde_json::Value>".to_string()
            }
        }
    }
}

fn emit_field(output: &mut String, name: &str, prop_def: &PropertyDef) {
    // Add comment about defaults if present
    if let Some(default) = &prop_def.default_value {
        output.push_str(&format!("    /// Meta-schema default: {}\n", default));
    }

    // Add serde rename attribute for special names
    let field_name = rust_field_name(name);
    if needs_rename(name, &field_name) {
        output.push_str(&format!("    #[serde(rename = \"{}\", skip_serializing_if = \"Option::is_none\")]\n", name));
    } else {
        output.push_str("    #[serde(skip_serializing_if = \"Option::is_none\")]\n");
    }

    // Emit the field
    output.push_str(&format!("    pub {}: Option<{}>,\n\n", field_name, prop_def.rust_type));
}

fn rust_field_name(name: &str) -> String {
    match name {
        "$id" => "schema_id".to_string(),
        "$schema" => "schema".to_string(),
        "$anchor" => "anchor".to_string(),
        "$ref" => "r#ref".to_string(),
        "$recursiveRef" => "recursive_ref".to_string(),
        "$recursiveAnchor" => "recursive_anchor".to_string(),
        "$vocabulary" => "vocabulary".to_string(),
        "$comment" => "comment".to_string(),
        "$defs" => "defs".to_string(),
        "if" => "r#if".to_string(),
        "then" => "then".to_string(),
        "else" => "r#else".to_string(),
        "const" => "r#const".to_string(),
        "enum" => "r#enum".to_string(),
        "type" => "r#type".to_string(),
        _ => {
            // Convert camelCase/PascalCase to snake_case
            let mut result = String::new();
            for (i, ch) in name.chars().enumerate() {
                if ch.is_uppercase() && i > 0 {
                    result.push('_');
                    result.push(ch.to_lowercase().next().unwrap());
                } else {
                    result.push(ch);
                }
            }
            result
        }
    }
}

fn needs_rename(original: &str, rust_name: &str) -> bool {
    // If it starts with $ or is a keyword, we need rename
    original.starts_with('$') || original != rust_name.trim_start_matches("r#")
}

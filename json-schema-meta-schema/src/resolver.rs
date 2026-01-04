use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::Path,
    rc::Rc,
};

use anyhow::{anyhow, bail, Context, Result};
use indexmap::IndexMap;
use url::Url;

use crate::bootstrap::{Dependency, Items, ObjectSchema, Schema, SchemaInner};

/// Identifies a schema node in the session *canonically*:
/// - `resource` is the schema resource's canonical base URI (no fragment)
/// - `pointer` is a JSON Pointer fragment beginning with `#` (e.g. "#/properties/x")
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SchemaLocation {
    pub resource: Url,
    pub pointer: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefKind {
    Ref,
    RecursiveRef,
}

#[derive(Debug, Clone)]
pub struct RefOccurrence {
    pub kind: RefKind,
    pub from: SchemaLocation, // where the keyword occurred (canonical location)
    pub raw: String,          // raw value in JSON
    pub resolved: Url,        // lexical resolution result (absolute URI, may be non-canonical)
}

#[derive(Debug)]
pub struct SchemaResource {
    /// Canonical URI for this schema resource (no fragment)
    pub canonical_uri: Url,

    /// Root schema object of the resource
    pub root: Schema,

    /// JSON Pointer index for this resource.
    ///
    /// IMPORTANT:
    /// This index includes *the full structural subtree*, even across embedded-resource boundaries.
    /// This is necessary to support non-canonical JSON Pointer references such as
    /// `root.json#/$defs/A/$defs/X` (discouraged by the spec but still resolvable).
    pub pointers: IndexMap<String, Schema>,

    /// `$anchor` index for this resource: anchor name -> JSON Pointer (within this resource)
    pub anchors: IndexMap<String, String>,

    /// All `$ref`/`$recursiveRef` occurrences within this resource (collected for convenience)
    pub refs: Vec<RefOccurrence>,
}

pub trait DocumentLoader {
    fn load(&self, uri: &Url) -> Result<String>;
}

/// Default loader: supports `file://` only.
/// (Spec warns that identifiers are not necessarily retrievable, so network fetch is not assumed.)
#[derive(Debug, Default)]
pub struct FsLoader;

impl DocumentLoader for FsLoader {
    fn load(&self, uri: &Url) -> Result<String> {
        match uri.scheme() {
            "file" => {
                let path = uri
                    .to_file_path()
                    .map_err(|_| anyhow!("Not a valid file:// URI: {uri}"))?;
                std::fs::read_to_string(&path)
                    .with_context(|| format!("Failed reading schema from {}", path.display()))
            }
            "http" | "https" => {
                bail!(
                    "HTTP(S) loading not enabled in FsLoader. \
                     Provide a custom DocumentLoader if you want network fetches: {uri}"
                );
            }
            _ => bail!("Unsupported URI scheme '{}' for loading: {uri}", uri.scheme()),
        }
    }
}

#[derive(Debug)]
pub struct Resolver<L: DocumentLoader> {
    loader: L,

    document_queue: VecDeque<Url>,
    queued: HashSet<Url>,
    loaded: HashSet<Url>,

    /// All discovered schema resources by canonical URI (no fragment)
    pub resources: HashMap<Url, SchemaResource>,

    /// Canonical owner (resource+pointer) for every node, keyed by Rc pointer identity
    node_owner: HashMap<*const SchemaInner, SchemaLocation>,
}

impl<L: DocumentLoader> Resolver<L> {
    pub fn new(loader: L) -> Self {
        Self {
            loader,
            document_queue: VecDeque::new(),
            queued: HashSet::new(),
            loaded: HashSet::new(),
            resources: HashMap::new(),
            node_owner: HashMap::new(),
        }
    }

    /// Resolve (load + index) a closure of documents reachable from `entry`.
    ///
    /// Returns the canonical URI of the entry document's root schema resource.
    pub fn resolve_session_from(&mut self, entry: &str) -> Result<Url> {
        let entry_uri = normalize_input_to_url(entry)?;
        self.enqueue_document(entry_uri.clone());

        let mut entry_root_resource: Option<Url> = None;

        while let Some(doc_id_uri) = self.document_queue.pop_front() {
            self.queued.remove(&doc_id_uri);

            // If we already have a resource at this identifier, there's nothing to load.
            if self.resources.contains_key(&doc_id_uri) {
                continue;
            }
            if self.loaded.contains(&doc_id_uri) {
                continue;
            }

            let contents = self
                .loader
                .load(&doc_id_uri)
                .with_context(|| format!("Loading schema document: {doc_id_uri}"))?;

            let root_schema: Schema = serde_json::from_str(&contents)
                .with_context(|| format!("Parsing schema document: {doc_id_uri}"))?;

            self.loaded.insert(doc_id_uri.clone());

            let root_resource_uri = self
                .index_document(&doc_id_uri, &root_schema)
                .with_context(|| format!("Indexing schema document: {doc_id_uri}"))?;

            if entry_root_resource.is_none() {
                entry_root_resource = Some(root_resource_uri);
            }
        }

        entry_root_resource.context("No documents were loaded (session is empty)")
    }

    /// Dereference an absolute URI (may be canonical or non-canonical).
    ///
    /// - Base part selects a schema resource
    /// - Fragment is:
    ///   - "" => resource root
    ///   - "/..." => JSON Pointer within that resource
    ///   - "foo" => `$anchor` named "foo"
    pub fn dereference(&self, uri: &Url) -> Result<(SchemaLocation, Schema)> {
        let base = strip_fragment(uri);
        let frag = uri.fragment().unwrap_or("");

        let res = self
            .resources
            .get(&base)
            .with_context(|| format!("Unknown schema resource: {base} (from URI {uri})"))?;

        let pointer = if frag.is_empty() {
            "#".to_string()
        } else if frag.starts_with('/') {
            format!("#{}", frag)
        } else {
            res.anchors
                .get(frag)
                .with_context(|| format!("Unknown $anchor '{frag}' in resource {base}"))?
                .clone()
        };

        let schema = res
            .pointers
            .get(&pointer)
            .with_context(|| format!("No schema found at {base}{pointer} (from URI {uri})"))?;

        let owner = self
            .node_owner
            .get(&Rc::as_ptr(schema))
            .cloned()
            .unwrap_or(SchemaLocation {
                resource: base,
                pointer,
            });

        Ok((owner, Rc::clone(schema)))
    }

    /// Lexical `$ref` resolution: resolve `raw` against `from.resource`, then dereference.
    pub fn resolve_ref(&self, from: &SchemaLocation, raw: &str) -> Result<(SchemaLocation, Schema)> {
        let resolved = from
            .resource
            .join(raw)
            .with_context(|| format!("Failed to resolve $ref '{raw}' against base {}", from.resource))?;
        self.dereference(&resolved)
    }

    /// Draft-2019-09 `$recursiveRef` resolution.
    ///
    /// You must supply the *dynamic scope* (validation path) as a stack of schema locations,
    /// **outermost first** (root at index 0), current schema last.
    ///
    /// This function implements the spec behavior:
    /// - resolve like `$ref`
    /// - if the *target schema* has `$recursiveAnchor: true`, compute a dynamic base URI by
    ///   finding the **outermost** schema on the dynamic path with `$recursiveAnchor: true`
    /// - re-resolve `"#"` against that dynamic base
    pub fn resolve_recursive_ref(
        &self,
        from: &SchemaLocation,
        raw: &str,
        dynamic_scope: &[SchemaLocation],
    ) -> Result<(SchemaLocation, Schema)> {
        if raw != "#" {
            bail!(
                "draft-2019-09 defines $recursiveRef behavior only for '#', got '{raw}'"
            );
        }

        // Step 1: initial resolution against current base
        let initial = from
            .resource
            .join(raw)
            .with_context(|| format!("Failed to resolve $recursiveRef '{raw}' against {}", from.resource))?;
        let (target_loc, target_schema) = self.dereference(&initial)?;

        // Step 2: if target schema isn't a recursive anchor, it behaves like $ref
        if !schema_has_recursive_anchor(&target_schema) {
            return Ok((target_loc, target_schema));
        }

        // Step 3: compute dynamic base = base URI of the outermost schema in dynamic scope with recursiveAnchor true
        let mut dynamic_base = from.resource.clone();

        for loc in dynamic_scope {
            let url = location_to_url(loc);
            let (_owner, schema) = self.dereference(&url)?;
            if schema_has_recursive_anchor(&schema) {
                dynamic_base = loc.resource.clone();
                break;
            }
        }

        // Step 4: re-resolve "#" against dynamic base
        let final_uri = dynamic_base
            .join(raw)
            .with_context(|| format!("Failed to resolve '#' against dynamic base {dynamic_base}"))?;
        self.dereference(&final_uri)
    }

    // -------------------
    // Loading + indexing
    // -------------------

    fn enqueue_document(&mut self, uri: Url) {
        let doc = strip_fragment(&uri);

        // If we already discovered this as a schema resource, we don't need to load it.
        if self.resources.contains_key(&doc) {
            return;
        }
        if self.loaded.contains(&doc) || self.queued.contains(&doc) {
            return;
        }
        self.document_queue.push_back(doc.clone());
        self.queued.insert(doc);
    }

    fn index_document(&mut self, document_uri: &Url, root: &Schema) -> Result<Url> {
        let initial_base = strip_fragment(document_uri);

        // Determine the document root schema resource canonical URI:
        // - if root has $id => resolve it against initial base
        // - else => initial base
        let root_resource_uri = determine_root_resource_uri(&initial_base, root)?;

        self.ensure_resource(&root_resource_uri, Rc::clone(root))?;

        let mut ctx = IndexCtx {
            resolver: self,
            stack: vec![ResourceFrame {
                base: root_resource_uri.clone(),
                pointer_tokens: Vec::new(),
            }],
        };

        ctx.visit(root)?;

        Ok(root_resource_uri)
    }

    fn ensure_resource(&mut self, canonical_uri: &Url, root_schema: Schema) -> Result<()> {
        let key = strip_fragment(canonical_uri);

        if self.resources.contains_key(&key) {
            // Spec-wise: a URI must not identify more than one schema.
            bail!("Duplicate schema resource URI discovered: {key}");
        }

        self.resources.insert(
            key.clone(),
            SchemaResource {
                canonical_uri: key.clone(),
                root: root_schema,
                pointers: IndexMap::new(),
                anchors: IndexMap::new(),
                refs: Vec::new(),
            },
        );

        Ok(())
    }
}

struct ResourceFrame {
    /// Schema resource base URI (canonical, no fragment)
    base: Url,

    /// JSON Pointer tokens from this resource root to the current node (unescaped tokens)
    pointer_tokens: Vec<String>,
}

struct IndexCtx<'a, L: DocumentLoader> {
    resolver: &'a mut Resolver<L>,
    stack: Vec<ResourceFrame>,
}

impl<'a, L: DocumentLoader> IndexCtx<'a, L> {
    fn visit(&mut self, node: &Schema) -> Result<()> {
        // If this node introduces a new schema resource via $id (and it's not already the
        // root of the *current* resource), push a new resource frame BEFORE processing siblings.
        let mut pushed_new_resource = false;

        if let SchemaInner::Object(obj) = &**node {
            if let Some(id) = obj.schema_id.as_deref() {
                let at_current_resource_root = self
                    .stack
                    .last()
                    .expect("resource stack empty")
                    .pointer_tokens
                    .is_empty();

                if !at_current_resource_root {
                    let parent_base = self.stack.last().unwrap().base.clone();
                    let new_base = resolve_id(&parent_base, id)?;

                    self.resolver.ensure_resource(&new_base, Rc::clone(node))?;

                    self.stack.push(ResourceFrame {
                        base: new_base,
                        pointer_tokens: Vec::new(), // resource root => "#"
                    });

                    pushed_new_resource = true;
                }
            }
        }

        // Insert into pointer index for ALL active resources (to support non-canonical pointer refs).
        for frame in &self.stack {
            let ptr = tokens_to_pointer(&frame.pointer_tokens);
            let res = self
                .resolver
                .resources
                .get_mut(&frame.base)
                .expect("resource missing while indexing");
            res.pointers.insert(ptr, Rc::clone(node));
        }

        // Record canonical owner of this node (top of stack)
        let owner_frame = self.stack.last().unwrap();
        let owner_loc = SchemaLocation {
            resource: owner_frame.base.clone(),
            pointer: tokens_to_pointer(&owner_frame.pointer_tokens),
        };
        self.resolver
            .node_owner
            .entry(Rc::as_ptr(node))
            .or_insert(owner_loc.clone());

        // Process keywords and traverse children
        if let SchemaInner::Object(obj) = &**node {
            self.process_object(obj, &owner_loc)?;
            self.traverse_children(obj)?;
        }

        if pushed_new_resource {
            self.stack.pop();
        }

        Ok(())
    }

    fn process_object(&mut self, obj: &ObjectSchema, owner_loc: &SchemaLocation) -> Result<()> {
        // Dialect enforcement: only draft-2019-09 in this implementation.
        if let Some(schema_uri) = obj.schema.as_deref() {
            let at_resource_root = self.stack.last().unwrap().pointer_tokens.is_empty();
            if !at_resource_root {
                bail!("$schema is only allowed at schema resource roots, found at {}", location_to_string(owner_loc));
            }
            if !is_draft_2019_09(schema_uri) {
                bail!("Unsupported dialect via $schema={schema_uri}. This resolver only supports draft-2019-09.");
            }
        }

        // $anchor: register only in owning resource (lexical scope)
        if let Some(anchor) = obj.anchor.as_deref() {
            let owning_res = self.stack.last().unwrap().base.clone();
            let owning_ptr = owner_loc.pointer.clone();
            let res = self.resolver.resources.get_mut(&owning_res).unwrap();

            if res.anchors.insert(anchor.to_string(), owning_ptr).is_some() {
                bail!("Duplicate $anchor '{anchor}' in resource {owning_res}");
            }
        }

        // $ref: lexical resolution against owning resource base
        if let Some(r) = obj.r#ref.as_deref() {
            let owning_res = self.stack.last().unwrap().base.clone();
            let resolved = owning_res.join(r).with_context(|| {
                format!("Failed to resolve $ref '{r}' against base {owning_res}")
            })?;

            self.resolver
                .resources
                .get_mut(&owning_res)
                .unwrap()
                .refs
                .push(RefOccurrence {
                    kind: RefKind::Ref,
                    from: owner_loc.clone(),
                    raw: r.to_string(),
                    resolved: resolved.clone(),
                });

            self.resolver.enqueue_document(strip_fragment(&resolved));
        }

        // $recursiveRef: lexical resolution (dynamic adjustment happens at evaluation time)
        if let Some(rr) = obj.recursive_ref.as_deref() {
            let owning_res = self.stack.last().unwrap().base.clone();
            let resolved = owning_res.join(rr).with_context(|| {
                format!("Failed to resolve $recursiveRef '{rr}' against base {owning_res}")
            })?;

            self.resolver
                .resources
                .get_mut(&owning_res)
                .unwrap()
                .refs
                .push(RefOccurrence {
                    kind: RefKind::RecursiveRef,
                    from: owner_loc.clone(),
                    raw: rr.to_string(),
                    resolved: resolved.clone(),
                });

            self.resolver.enqueue_document(strip_fragment(&resolved));
        }

        Ok(())
    }

    fn traverse_children(&mut self, obj: &ObjectSchema) -> Result<()> {
        // $defs
        for (k, s) in obj.defs_iter() {
            self.visit_child(&["$defs", k], s)?;
        }

        // legacy: definitions
        for (k, s) in obj.definitions_iter() {
            self.visit_child(&["definitions", k], s)?;
        }

        // legacy: dependencies (schema form)
        for (k, dep) in obj.dependencies_iter() {
            if let Dependency::Schema(s) = dep {
                self.visit_child(&["dependencies", k], s)?;
            }
        }

        // applicators: allOf/anyOf/oneOf
        if let Some(all) = obj.all_of.as_ref() {
            for (i, s) in all.iter().enumerate() {
                let i = i.to_string();
                self.visit_child(&["allOf", &i], s)?;
            }
        }
        if let Some(any) = obj.any_of.as_ref() {
            for (i, s) in any.iter().enumerate() {
                let i = i.to_string();
                self.visit_child(&["anyOf", &i], s)?;
            }
        }
        if let Some(one) = obj.one_of.as_ref() {
            for (i, s) in one.iter().enumerate() {
                let i = i.to_string();
                self.visit_child(&["oneOf", &i], s)?;
            }
        }

        // not / if / then / else
        if let Some(s) = obj.not.as_ref() {
            self.visit_child(&["not"], s.as_ref())?;
        }
        if let Some(s) = obj.r#if.as_ref() {
            self.visit_child(&["if"], s.as_ref())?;
        }
        if let Some(s) = obj.then.as_ref() {
            self.visit_child(&["then"], s.as_ref())?;
        }
        if let Some(s) = obj.r#else.as_ref() {
            self.visit_child(&["else"], s.as_ref())?;
        }

        // object applicators
        for (k, s) in obj.properties_iter() {
            self.visit_child(&["properties", k], s)?;
        }
        for (k, s) in obj.pattern_properties_iter() {
            self.visit_child(&["patternProperties", k], s)?;
        }
        if let Some(s) = obj.additional_properties.as_ref() {
            self.visit_child(&["additionalProperties"], s.as_ref())?;
        }
        if let Some(s) = obj.unevaluated_properties.as_ref() {
            self.visit_child(&["unevaluatedProperties"], s.as_ref())?;
        }
        if let Some(s) = obj.property_names.as_ref() {
            self.visit_child(&["propertyNames"], s.as_ref())?;
        }
        for (k, s) in obj.dependent_schemas_iter() {
            self.visit_child(&["dependentSchemas", k], s)?;
        }

        // array applicators
        if let Some(items) = obj.items.as_ref() {
            match items {
                Items::Schema(s) => {
                    self.visit_child(&["items"], s)?;
                }
                Items::SchemaArray(v) => {
                    for (i, s) in v.iter().enumerate() {
                        let i = i.to_string();
                        self.visit_child(&["items", &i], s)?;
                    }
                }
            }
        }
        if let Some(s) = obj.additional_items.as_ref() {
            self.visit_child(&["additionalItems"], s.as_ref())?;
        }
        if let Some(s) = obj.contains.as_ref() {
            self.visit_child(&["contains"], s.as_ref())?;
        }
        if let Some(s) = obj.unevaluated_items.as_ref() {
            self.visit_child(&["unevaluatedItems"], s.as_ref())?;
        }

        // content schema
        if let Some(s) = obj.content_schema.as_ref() {
            self.visit_child(&["contentSchema"], s.as_ref())?;
        }

        Ok(())
    }

    fn visit_child(&mut self, tokens: &[&str], child: &Schema) -> Result<()> {
        // Push tokens onto *all active resources*' pointer paths
        for t in tokens {
            for frame in &mut self.stack {
                frame.pointer_tokens.push((*t).to_string());
            }
        }

        let r = self.visit(child);

        // Pop back
        for _ in tokens {
            for frame in &mut self.stack {
                frame.pointer_tokens.pop();
            }
        }

        r
    }
}

// ---------------------
// Helpers (URI/pointer)
// ---------------------

fn normalize_input_to_url(input: &str) -> Result<Url> {
    if let Ok(mut url) = Url::parse(input) {
        url.set_fragment(None);
        return Ok(url);
    }

    let path = Path::new(input);
    let abs = std::fs::canonicalize(path)
        .with_context(|| format!("Failed to canonicalize path: {}", path.display()))?;
    Url::from_file_path(&abs).map_err(|_| anyhow!("Failed to convert path to file:// URI: {}", abs.display()))
}

fn strip_fragment(u: &Url) -> Url {
    let mut c = u.clone();
    c.set_fragment(None);
    c
}

fn determine_root_resource_uri(initial_base: &Url, root: &Schema) -> Result<Url> {
    match &**root {
        SchemaInner::Bool(_) => Ok(initial_base.clone()),
        SchemaInner::Object(obj) => {
            if let Some(id) = obj.schema_id.as_deref() {
                resolve_id(initial_base, id)
            } else {
                Ok(initial_base.clone())
            }
        }
    }
}

fn resolve_id(parent_base: &Url, id: &str) -> Result<Url> {
    let mut resolved = parent_base
        .join(id)
        .with_context(|| format!("Failed to resolve $id '{id}' against base {parent_base}"))?;

    match resolved.fragment() {
        Some("") => {
            // empty fragment: normalize away (spec says authors shouldn't rely on it)
            resolved.set_fragment(None);
        }
        Some(f) => bail!("$id MUST NOT include a fragment; got fragment '#{f}' in '{id}'"),
        None => {}
    }

    Ok(strip_fragment(&resolved))
}

fn tokens_to_pointer(tokens: &[String]) -> String {
    let mut out = String::from("#");
    for t in tokens {
        out.push('/');
        out.push_str(&escape_json_pointer_token(t));
    }
    out
}

fn escape_json_pointer_token(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

fn is_draft_2019_09(schema_uri: &str) -> bool {
    let s = schema_uri.trim_end_matches('#');
    matches!(
        s,
        "https://json-schema.org/draft/2019-09/schema" | "http://json-schema.org/draft/2019-09/schema"
    )
}

fn schema_has_recursive_anchor(schema: &Schema) -> bool {
    match &**schema {
        SchemaInner::Object(o) => o.recursive_anchor(),
        SchemaInner::Bool(_) => false,
    }
}

fn location_to_url(loc: &SchemaLocation) -> Url {
    let mut u = loc.resource.clone();
    let frag = loc.pointer.strip_prefix('#').unwrap_or("");
    u.set_fragment(Some(frag));
    u
}

fn location_to_string(loc: &SchemaLocation) -> String {
    format!("{}{}", loc.resource, loc.pointer)
}

//! Swagger 2.0 front-end.
//!
//! * `definitions` become the schema root the normal generator understands (`$ref`s already
//!   use `#/definitions/..`).
//! * `paths` are flattened into [`Op`]s: one request struct per operation, plus its success
//!   response, which `gen.rs` turns into items inside a per-HTTP-method module.

use crate::input::{Override, OverrideKey};
use crate::names::pascal;
use serde_json::{Map, Value};

/// Java/Kotlin boxed primitives that Swagger generators emit as empty object schemas.
const BOXED: &[(&str, &str)] = &[
    ("Float", "f32"),
    ("Double", "f64"),
    ("Short", "i16"),
    ("Byte", "i8"),
    ("Integer", "i32"),
    ("Long", "i64"),
    ("BigDecimal", "f64"),
    ("BigInteger", "i64"),
];

pub const METHODS: &[&str] = &["get", "post", "put", "delete", "patch", "head", "options"];

pub struct Param {
    pub name: String,
    /// `path`, `query`, `header`, `formData` or `body`.
    pub loc: String,
    pub required: bool,
    pub schema: Value,
    pub doc: Option<String>,
}

pub struct Op {
    /// Lower-case HTTP method, also the module key.
    pub method: String,
    pub path: String,
    /// PascalCase operation name (from `operationId`, else from the path).
    pub name: String,
    pub doc: Option<String>,
    pub params: Vec<Param>,
    /// `(status code, schema)` of the first 2xx response that has one.
    pub response: Option<(String, Value)>,
}

pub struct Prepared {
    pub root: Value,
    pub ops: Vec<Op>,
    pub warnings: Vec<String>,
}

pub fn prepare(doc: Value, overrides: &[Override], want_paths: bool) -> Result<Prepared, String> {
    let Value::Object(doc) = doc else {
        return Err("a Swagger document must be a JSON object".into());
    };
    if doc.contains_key("openapi") {
        return Err("this is an OpenAPI 3.x document; `swagger!` only supports Swagger 2.0 \
                    (use `json_schema!` on a hand-extracted schema instead)"
            .into());
    }
    match doc.get("swagger").and_then(Value::as_str) {
        Some(v) if v.starts_with("2.") || v == "2" => {}
        Some(v) => return Err(format!("unsupported Swagger version \"{v}\"; expected \"2.0\"")),
        None => {
            return Err("missing `\"swagger\": \"2.0\"`; for plain JSON Schema use `json_schema!`".into());
        }
    }
    let defs = match doc.get("definitions") {
        Some(Value::Object(d)) => d.clone(),
        _ => return Err("the document has no `definitions` object, so there is nothing to generate".into()),
    };

    let mut warnings = vec![];
    let overridden = |name: &str| {
        let p = pascal(name, "T");
        overrides.iter().any(|o| matches!(&o.key, OverrideKey::Type(n) if *n == p))
    };
    for (name, schema) in &defs {
        let Value::Object(s) = schema else { continue };
        if s.contains_key("discriminator") {
            warnings.push(format!(
                "definition `{name}` uses Swagger `discriminator` polymorphism, which is not supported; \
                 it is generated as an ordinary struct (subtypes via `allOf` are merged)."
            ));
        }
        let empty_object = !s.keys().any(|k| !matches!(k.as_str(), "properties" | "description" | "title"))
            && s.get("properties").and_then(Value::as_object).map_or(true, Map::is_empty);
        if empty_object && !overridden(name) {
            if let Some((_, rust)) = BOXED.iter().find(|(n, _)| n == name) {
                warnings.push(format!(
                    "definition `{name}` is an empty object schema. Swagger generators emit that for the boxed Java \
                     type `{name}`, which is really a number, but here it becomes an alias of a JSON map. \
                     If it is meant to be a number, add `overrides {{ {name} = {rust} }}`."
                ));
            }
        }
    }

    let ops = if want_paths { extract_ops(&doc, &mut warnings) } else { vec![] };

    let mut root = Map::new();
    root.insert("definitions".into(), Value::Object(defs));
    Ok(Prepared { root: Value::Object(root), ops, warnings })
}

fn resolve_shared<'a>(doc: &'a Map<String, Value>, v: &'a Value, section: &str) -> Option<&'a Value> {
    match v.get("$ref").and_then(Value::as_str) {
        Some(r) => {
            let name = r.strip_prefix(&format!("#/{section}/"))?;
            doc.get(section)?.get(name)
        }
        None => Some(v),
    }
}

pub fn op_name(path: &str, operation_id: Option<&str>) -> String {
    if let Some(id) = operation_id {
        let p = pascal(id, "Op");
        if !p.is_empty() {
            return p;
        }
    }
    let name: String = path
        .split('/')
        .filter(|s| !s.is_empty() && !(s.starts_with('{') && s.ends_with('}')))
        .map(|s| pascal(s, "V"))
        .collect();
    if name.is_empty() {
        "Root".into()
    } else {
        name
    }
}

fn describe_default(v: &Value) -> String {
    match v {
        Value::String(s) => format!("Default: `{s}`."),
        other => format!("Default: `{other}`."),
    }
}

fn convert_param(p: &Map<String, Value>) -> Option<Param> {
    let name = p.get("name")?.as_str()?.to_string();
    let loc = p.get("in")?.as_str()?.to_string();
    let mut note = None;
    let schema = if let Some(s) = p.get("schema") {
        s.clone()
    } else {
        let mut m = Map::new();
        for k in [
            "type", "format", "enum", "items", "minimum", "maximum", "exclusiveMinimum", "exclusiveMaximum",
            "minLength", "maxLength", "pattern", "uniqueItems", "minItems", "maxItems", "x-nullable", "nullable",
        ] {
            if let Some(v) = p.get(k) {
                m.insert(k.into(), v.clone());
            }
        }
        // Request fields are `Option<T>`, so a default is documented rather than baked in. (Swagger
        // generators also emit it as a string even for integers, e.g. `"default": "0"`.)
        if let Some(d) = p.get("default") {
            note = Some(describe_default(d));
        }
        Value::Object(m)
    };
    let mut doc_parts: Vec<String> = vec![];
    if let Some(d) = p.get("description").and_then(Value::as_str) {
        // generators often just repeat the parameter name as its description
        if d != name {
            doc_parts.push(d.to_string());
        }
    }
    if let Some(n) = note {
        doc_parts.push(n);
    }
    doc_parts.push(format!("_{loc} parameter_"));
    // Swagger requires path parameters to be required, even when a generator forgot to say so.
    let required = loc == "path" || p.get("required") == Some(&Value::Bool(true));
    Some(Param { name, loc, required, schema, doc: Some(doc_parts.join("\n\n")) })
}

fn extract_ops(doc: &Map<String, Value>, warnings: &mut Vec<String>) -> Vec<Op> {
    let Some(Value::Object(paths)) = doc.get("paths") else { return vec![] };
    let mut ops = vec![];
    for (path, item) in paths {
        let Value::Object(item) = item else { continue };
        for method in METHODS {
            let Some(Value::Object(op)) = item.get(*method) else { continue };

            // path-level parameters first, operation-level ones override by (name, in)
            let mut params: Vec<Param> = vec![];
            let lists = [item.get("parameters"), op.get("parameters")];
            for list in lists.into_iter().flatten() {
                let Value::Array(list) = list else { continue };
                for raw in list {
                    let Some(Value::Object(p)) = resolve_shared(doc, raw, "parameters") else {
                        warnings.push(format!("{} {path}: could not resolve a parameter, skipped", method.to_uppercase()));
                        continue;
                    };
                    if let Some(param) = convert_param(p) {
                        params.retain(|e| !(e.name == param.name && e.loc == param.loc));
                        params.push(param);
                    }
                }
            }

            // first 2xx response that carries a schema
            let mut response = None;
            if let Some(Value::Object(rs)) = op.get("responses") {
                let mut codes: Vec<&String> = rs.keys().filter(|k| k.starts_with('2')).collect();
                codes.sort();
                for code in codes {
                    if let Some(r) = resolve_shared(doc, &rs[code], "responses") {
                        if let Some(schema) = r.get("schema") {
                            response = Some((code.clone(), schema.clone()));
                            break;
                        }
                    }
                }
            }

            let summary = op
                .get("summary")
                .or_else(|| op.get("description"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            ops.push(Op {
                method: (*method).to_string(),
                path: path.clone(),
                name: op_name(path, op.get("operationId").and_then(Value::as_str)),
                doc: summary,
                params,
                response,
            });
        }
    }
    ops
}

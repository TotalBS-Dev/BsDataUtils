//! Walks the JSON Schema and builds the IR (`ir.rs`).

use crate::input::*;
use crate::ir::*;
use crate::names::{esc, pascal, snake};
use crate::swagger::{Op, METHODS};
use proc_macro2::Span;
use quote::quote;
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

type Obj = Map<String, Value>;

const META_KEYS: &[&str] = &[
    "$schema", "$id", "$defs", "definitions", "title", "description", "$comment", "examples",
    "default", "$anchor", "$vocabulary", "deprecated", "readOnly", "writeOnly",
];

/// Conventional names for the payload key of an adjacently tagged enum.
const CONTENT_KEYS: &[&str] = &["content", "data", "payload", "value", "body", "contents"];

pub struct Ctx {
    root: Rc<Value>,
    schema_span: Span,
    root_name: String,
    root_opt: Option<String>,
    deny_unknown: Option<bool>,
    lenient: Lenient,
    pub map_type: syn::Path,
    pub set_type: Option<syn::Path>,
    pub overrides: Vec<Override>,
    pub patches: Vec<TypePatch>,
    explain: Vec<(String, Span, bool)>,

    pub items: Vec<Item>,
    pub errors: Vec<syn::Error>,
    pub warnings: Vec<String>,
    pub renames: HashMap<String, String>,

    // swagger! operations / modules
    pub ops: Vec<Op>,
    pub modules: Vec<ModRename>,
    pub request_derive: Vec<syn::Path>,
    serialize_all: bool,
    cur_module: Option<String>,
    cur_prefix: String,
    module_of: HashMap<String, String>,
    locals: HashMap<String, String>,

    taken: HashSet<String>,
    def_names: HashMap<String, String>,
    dedupe: HashMap<String, Ty>,
    defined: HashSet<String>,
    default_counter: usize,
    depth: usize,
}

enum Kind {
    Enum,
    OneOf,
    AllOf,
    Struct,
    Plain,
}

enum Plan {
    Internal { tag: String },
    Adjacent { tag: String, content: String },
    Untagged,
}

struct Br<'a> {
    raw: &'a Value,
    res: &'a Value,
    ref_name: Option<String>,
    rptr: String,
}

// ---------------------------------------------------------------------------------------------
// free helpers
// ---------------------------------------------------------------------------------------------

fn is_str(v: &Value, s: &str) -> bool {
    v.as_str() == Some(s)
}

fn description(obj: &Obj) -> Option<String> {
    obj.get("description").and_then(Value::as_str).map(str::to_owned)
}

pub fn resolve<'a>(root: &'a Value, r: &str) -> Result<(&'a Value, String), String> {
    if r == "#" {
        return Ok((root, "#".into()));
    }
    let p = r.strip_prefix('#').ok_or_else(|| {
        format!("unsupported `$ref` \"{r}\": only same-document references (\"#/...\") are supported")
    })?;
    let t = root.pointer(p).ok_or_else(|| format!("unresolved `$ref` \"{r}\""))?;
    Ok((t, r.to_string()))
}

fn canon(v: &Value, out: &mut String) {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            out.push('{');
            for k in keys {
                out.push_str(&Value::String(k.clone()).to_string());
                out.push(':');
                canon(&m[k], out);
                out.push(',');
            }
            out.push('}');
        }
        Value::Array(a) => {
            out.push('[');
            for x in a {
                canon(x, out);
                out.push(',');
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// Structural identity of an inline schema (documentation-only keys at the top level are ignored).
fn canon_key(schema: &Value) -> String {
    let mut s = schema.clone();
    if let Value::Object(o) = &mut s {
        for k in ["description", "$comment", "examples"] {
            o.remove(k);
        }
    }
    let mut out = String::new();
    canon(&s, &mut out);
    out
}

fn path_string(p: &syn::Path) -> String {
    quote!(#p).to_string().replace(' ', "")
}

fn branches(obj: &Obj) -> Option<(&'static str, &Vec<Value>)> {
    for key in ["oneOf", "anyOf"] {
        if let Some(Value::Array(a)) = obj.get(key) {
            return Some((key, a));
        }
    }
    None
}

fn is_null_branch(b: &Value) -> bool {
    b.get("type").map_or(false, |t| is_str(t, "null")) || matches!(b.get("const"), Some(Value::Null))
}

/// If the schema is "T or null", returns the schema for T.
fn strip_null(obj: &Obj) -> Option<Value> {
    let mut o = obj.clone();
    for key in ["nullable", "x-nullable"] {
        if o.get(key) == Some(&Value::Bool(true)) {
            o.remove(key);
            return Some(Value::Object(o));
        }
    }
    if let Some(Value::Array(ts)) = o.get("type") {
        if ts.iter().any(|t| is_str(t, "null")) {
            let rest: Vec<Value> = ts.iter().filter(|t| !is_str(t, "null")).cloned().collect();
            return match rest.len() {
                0 => None,
                1 => {
                    o.insert("type".into(), rest.into_iter().next().unwrap());
                    Some(Value::Object(o))
                }
                _ => {
                    o.insert("type".into(), Value::Array(rest));
                    Some(Value::Object(o))
                }
            };
        }
    }
    if let Some(Value::Array(vs)) = o.get("enum") {
        if vs.iter().any(Value::is_null) {
            let rest: Vec<Value> = vs.iter().filter(|v| !v.is_null()).cloned().collect();
            if rest.is_empty() {
                return None;
            }
            o.insert("enum".into(), Value::Array(rest));
            return Some(Value::Object(o));
        }
    }
    for key in ["oneOf", "anyOf"] {
        if let Some(Value::Array(bs)) = o.get(key) {
            if bs.iter().any(is_null_branch) {
                let rest: Vec<Value> = bs.iter().filter(|b| !is_null_branch(b)).cloned().collect();
                return match rest.len() {
                    0 => None,
                    1 => Some(rest.into_iter().next().unwrap()),
                    _ => {
                        o.insert(key.into(), Value::Array(rest));
                        Some(Value::Object(o))
                    }
                };
            }
        }
    }
    None
}

/// `type: ["string", "integer"]` => `oneOf: [{type: string}, {type: integer}]`
fn expand_multitype(obj: &Obj) -> Option<Value> {
    if let Some(Value::Array(ts)) = obj.get("type") {
        if ts.len() > 1 {
            let mut o = obj.clone();
            o.remove("type");
            let bs: Vec<Value> = ts.iter().map(|t| serde_json::json!({ "type": t })).collect();
            o.insert("oneOf".into(), Value::Array(bs));
            return Some(Value::Object(o));
        }
    }
    None
}

fn unsupported(obj: &Obj) -> Option<&'static str> {
    const TABLE: &[(&str, &str)] = &[
        ("if", "`if`/`then`/`else` is not supported (usually an enum disguised as a struct)"),
        ("not", "`not` is not supported"),
        ("patternProperties", "`patternProperties` is not supported"),
        ("dependentSchemas", "`dependentSchemas` is not supported"),
        ("dependencies", "`dependencies` is not supported"),
    ];
    TABLE.iter().find(|(k, _)| obj.contains_key(*k)).map(|(_, why)| *why)
}

fn is_struct(obj: &Obj) -> bool {
    let props = obj
        .get("properties")
        .and_then(Value::as_object)
        .map_or(false, |p| !p.is_empty());
    let is_object = obj.get("type").map_or(false, |t| is_str(t, "object")) || obj.contains_key("properties");
    props || (is_object && obj.get("additionalProperties") == Some(&Value::Bool(false)))
}

fn is_objectish(v: &Value) -> bool {
    v.as_object().map_or(false, |o| {
        o.get("type").map_or(false, |t| is_str(t, "object")) || o.contains_key("properties")
    })
}

fn const_str(v: &Value) -> Option<String> {
    if let Some(Value::String(s)) = v.get("const") {
        return Some(s.clone());
    }
    if let Some(Value::Array(a)) = v.get("enum") {
        if a.len() == 1 {
            return a[0].as_str().map(str::to_owned);
        }
    }
    None
}

/// Properties of an object schema that are pinned to a single string value.
fn disc_props(v: &Value) -> Vec<(String, String)> {
    let mut out = vec![];
    if let Some(Value::Object(p)) = v.get("properties") {
        for (k, s) in p {
            if let Some(c) = const_str(s) {
                out.push((k.clone(), c));
            }
        }
    }
    out
}

fn int_of(v: &Value) -> Option<i128> {
    match v {
        Value::Number(n) => n.as_i64().map(i128::from).or_else(|| n.as_u64().map(i128::from)),
        _ => None,
    }
}

fn repr_for(vals: &[i128]) -> &'static str {
    let min = vals.iter().copied().min().unwrap_or(0);
    let max = vals.iter().copied().max().unwrap_or(0);
    if min >= 0 {
        if max <= u8::MAX as i128 {
            "u8"
        } else if max <= u16::MAX as i128 {
            "u16"
        } else if max <= u32::MAX as i128 {
            "u32"
        } else {
            "u64"
        }
    } else if min >= i8::MIN as i128 && max <= i8::MAX as i128 {
        "i8"
    } else if min >= i16::MIN as i128 && max <= i16::MAX as i128 {
        "i16"
    } else if min >= i32::MIN as i128 && max <= i32::MAX as i128 {
        "i32"
    } else {
        "i64"
    }
}

fn unique(set: &mut HashSet<String>, base: String) -> String {
    if set.insert(base.clone()) {
        return base;
    }
    let mut i = 2;
    loop {
        let c = format!("{base}{i}");
        if set.insert(c.clone()) {
            return c;
        }
        i += 1;
    }
}

fn type_variant_name(res: &Value, idx: usize) -> String {
    match res.get("type").and_then(Value::as_str) {
        Some("string") => "String".into(),
        Some("integer") => "Integer".into(),
        Some("number") => "Number".into(),
        Some("boolean") => "Boolean".into(),
        Some("array") => "Array".into(),
        Some("object") => "Object".into(),
        _ if res.get("properties").is_some() => "Object".into(),
        _ => format!("Variant{idx}"),
    }
}

fn ov_to_ty(v: &OverrideVal) -> Ty {
    match v {
        OverrideVal::Ty(t) => Ty::Ext(t.clone()),
        _ => Ty::Value,
    }
}

// ---------------------------------------------------------------------------------------------
// Ctx
// ---------------------------------------------------------------------------------------------

impl Ctx {
    pub fn new(root: Value, schema_span: Span, input: &mut Input) -> Self {
        let explain = input.explain.iter().map(|(n, s)| (n.clone(), *s, false)).collect();
        Ctx {
            root: Rc::new(root),
            schema_span,
            root_name: String::new(),
            root_opt: input.root.clone(),
            deny_unknown: input.deny_unknown_fields,
            lenient: std::mem::replace(&mut input.lenient, Lenient::No),
            map_type: input
                .map_type
                .clone()
                .unwrap_or_else(|| syn::parse_quote!(::std::collections::HashMap)),
            set_type: input.set_type.clone(),
            overrides: std::mem::take(&mut input.overrides),
            patches: std::mem::take(&mut input.patches),
            explain,
            items: vec![],
            errors: vec![],
            warnings: vec![],
            renames: HashMap::new(),
            ops: vec![],
            modules: std::mem::take(&mut input.modules),
            request_derive: input.request_derive.clone(),
            serialize_all: input.serialize_all_params,
            cur_module: None,
            cur_prefix: String::new(),
            module_of: HashMap::new(),
            locals: HashMap::new(),
            taken: HashSet::new(),
            def_names: HashMap::new(),
            dedupe: HashMap::new(),
            defined: HashSet::new(),
            default_counter: 0,
            depth: 0,
        }
    }

    // ------------------------------------------------------------------ plumbing

    fn err(&mut self, msg: String) {
        self.errors.push(syn::Error::new(self.schema_span, msg));
    }

    fn alloc_name(&mut self, base: String) -> String {
        let base = if base.is_empty() { "Unnamed".to_string() } else { base };
        if self.taken.insert(base.clone()) {
            return base;
        }
        let mut i = 2;
        loop {
            let c = format!("{base}{i}");
            if self.taken.insert(c.clone()) {
                self.warnings.push(format!(
                    "name collision: `{base}` is already used, so `{c}` was generated instead. \
                     Rename it with `patch {{ {c} {{ name = \"...\" }} }}`."
                ));
                return c;
            }
            i += 1;
        }
    }

    fn is_lenient(&self, name: &str) -> bool {
        match &self.lenient {
            Lenient::All => true,
            Lenient::Some(v) => v.iter().any(|n| n == name),
            Lenient::No => false,
        }
    }

    /// Record an "unrepresentable" error (or accept it when lenient). Returns a doc note for aliases.
    fn fail(&mut self, ptr: &str, name: &str, reason: &str) -> String {
        let note = format!("Unsupported schema ({reason}); represented as `serde_json::Value`.");
        if self.is_lenient(name) {
            return note;
        }
        let msg = format!(
            "cannot generate `{name}`: {reason}\n  --> schema at {ptr}\n  \
             help: add an override, e.g.\n        overrides {{ \"{ptr}\" = raw }}                 // opaque serde_json::Value\n        \
             overrides {{ {name} = crate::path::{name} }}    // hand-write all of it\n  \
             help: or set `lenient = true` (or `lenient = [\"{name}\"]`) to fall back to serde_json::Value"
        );
        self.err(msg);
        note
    }

    fn explain(&mut self, name: &str, text: String) {
        if let Some(e) = self.explain.iter_mut().find(|e| e.0 == name) {
            e.2 = true;
            self.warnings.push(format!("explain `{name}`: {text}"));
        }
    }

    fn find_override(&mut self, pred: impl Fn(&OverrideKey) -> bool) -> Option<Ty> {
        for o in &mut self.overrides {
            if pred(&o.key) && !matches!(o.val, OverrideVal::Hint(_)) {
                o.used = true;
                return Some(ov_to_ty(&o.val));
            }
        }
        None
    }

    fn type_override(&mut self, name: &str, ptr: &str) -> Option<Ty> {
        self.find_override(|k| matches!(k, OverrideKey::Type(n) if n == name))
            .or_else(|| self.find_override(|k| matches!(k, OverrideKey::Pointer(p) if p == ptr)))
    }

    fn find_hint(&mut self, name: &str) -> Option<Hint> {
        for o in &mut self.overrides {
            if let (OverrideKey::Type(n), OverrideVal::Hint(h)) = (&o.key, &o.val) {
                if n == name {
                    o.used = true;
                    return Some(h.clone());
                }
            }
        }
        None
    }

    fn variant_override(&mut self, owner: &str, wire: Option<&str>, rust: &str) -> Option<Ty> {
        self.find_override(|k| {
            matches!(k, OverrideKey::Variant { ty, variant }
                if ty == owner && (Some(variant.as_str()) == wire || variant == rust))
        })
    }

    fn field_patch(&mut self, owner: &str, wire: &str, rust: &str) -> FieldPatch {
        for p in &mut self.patches {
            if p.ty != owner {
                continue;
            }
            p.used = true;
            for f in &mut p.fields {
                if f.field == wire || f.field == rust {
                    f.used = true;
                    return f.patch.clone();
                }
            }
        }
        FieldPatch::default()
    }

    fn push(&mut self, base: &str, doc: Option<String>, kind: ItemKind) {
        let module = self.cur_module.clone();
        let local = match &module {
            // `GetMapsLatestSort` inside module `get` is just `MapsLatestSort`
            Some(_) => base
                .strip_prefix(self.cur_prefix.as_str())
                .filter(|r| r.chars().next().map_or(false, char::is_uppercase))
                .unwrap_or(base)
                .to_string(),
            None => base.to_string(),
        };
        if let Some(m) = &module {
            self.module_of.insert(base.to_string(), m.clone());
            self.locals.insert(base.to_string(), local.clone());
        }
        self.items.push(Item { base: base.to_string(), doc, kind, module, local, op: None, response: None, });
    }

    // ------------------------------------------------------------------ entry point

    pub fn run(&mut self) {
        let root = self.root.clone();
        let robj = match &*root {
            Value::Object(o) => o,
            _ => {
                self.err("the root of the schema must be an object".into());
                return;
            }
        };

        // Does the root itself describe a type (as opposed to just carrying `$defs`)?
        let shape_keys: Vec<&String> = robj.keys().filter(|k| !META_KEYS.contains(&k.as_str())).collect();
        let only_ref = shape_keys.len() == 1 && shape_keys[0] == "$ref";
        let has_shape = !shape_keys.is_empty() && (!only_ref || self.root_opt.is_some());
        if has_shape {
            let base = robj
                .get("title")
                .and_then(Value::as_str)
                .map(|t| pascal(t, "T"))
                .filter(|s| !s.is_empty())
                .or_else(|| self.root_opt.as_ref().map(|r| pascal(r, "T")))
                .unwrap_or_else(|| "Root".to_string());
            self.root_name = self.alloc_name(base);
        }

        // Reserve a name for every definition up front, so anonymous types can't steal them.
        let mut defs: Vec<(String, String, &Value)> = vec![];
        for sect in ["$defs", "definitions"] {
            if let Some(Value::Object(d)) = robj.get(sect) {
                for (key, schema) in d {
                    let name = self.alloc_name(pascal(key, "T"));
                    let ptr = format!("#/{sect}/{}", esc(key));
                    self.def_names.insert(ptr.clone(), name.clone());
                    defs.push((name, ptr, schema));
                }
            }
        }

        if has_shape {
            let name = self.root_name.clone();
            if self.type_override(&name, "#").is_none() {
                self.defined.insert(name.clone());
                self.define_named(&name, &root, "#");
            }
        }
        for (name, ptr, schema) in defs {
            if self.type_override(&name, &ptr).is_some() {
                continue;
            }
            if self.defined.insert(name.clone()) {
                self.define_named(&name, schema, &ptr);
            }
        }
        let ops = std::mem::take(&mut self.ops);
        for op in &ops {
            self.define_op(op);
        }
    }

    // ------------------------------------------------------------------ types in field position

    pub fn ty_for(&mut self, schema: &Value, ptr: &str, hint: &str) -> Ty {
        if let Some(t) = self.find_override(|k| matches!(k, OverrideKey::Pointer(p) if p == ptr)) {
            return t;
        }
        self.depth += 1;
        if self.depth > 256 {
            self.depth -= 1;
            self.err(format!("schema at {ptr} is nested (or recursive through a non-`$defs` `$ref`) too deeply"));
            return Ty::Value;
        }
        let ty = self.ty_for_inner(schema, ptr, hint);
        self.depth -= 1;
        ty
    }

    fn ty_for_inner(&mut self, schema: &Value, ptr: &str, hint: &str) -> Ty {
        let obj = match schema {
            Value::Bool(_) => return Ty::Value,
            Value::Object(o) => o,
            _ => {
                self.err(format!("expected a schema object at {ptr}"));
                return Ty::Value;
            }
        };
        if let Some(r) = obj.get("$ref").and_then(Value::as_str) {
            return self.ty_for_ref(r, ptr, hint);
        }
        if let Some(stripped) = strip_null(obj) {
            return self.ty_for(&stripped, ptr, hint).option();
        }
        if let Some(expanded) = expand_multitype(obj) {
            return self.ty_for(&expanded, ptr, hint);
        }
        if let Some(why) = unsupported(obj) {
            self.fail(ptr, hint, why);
            return Ty::Value;
        }
        match self.kind(obj) {
            Kind::Plain => self.plain(obj, ptr, hint),
            _ => self.inline_named(schema, ptr, hint),
        }
    }

    fn ty_for_ref(&mut self, r: &str, ptr: &str, hint: &str) -> Ty {
        let root = self.root.clone();
        let (target, tptr) = match resolve(&root, r) {
            Ok(x) => x,
            Err(e) => {
                self.err(format!("at {ptr}: {e}"));
                return Ty::Value;
            }
        };
        let base = if tptr == "#" {
            Some(self.root_name.clone()).filter(|n| !n.is_empty())
        } else {
            self.def_names.get(&tptr).cloned()
        };
        match base {
            Some(base) => {
                if let Some(t) = self.type_override(&base, &tptr) {
                    return t;
                }
                if self.defined.insert(base.clone()) {
                    self.define_named(&base, target, &tptr);
                }
                Ty::Named(base)
            }
            None => self.ty_for(target, &tptr, hint),
        }
    }

    fn kind(&self, obj: &Obj) -> Kind {
        if obj.contains_key("enum") {
            return Kind::Enum;
        }
        if let Some((_, bs)) = branches(obj) {
            if bs.len() > 1 {
                return Kind::OneOf;
            }
        }
        if let Some(Value::Array(a)) = obj.get("allOf") {
            if a.len() > 1 || obj.contains_key("properties") {
                return Kind::AllOf;
            }
        }
        if is_struct(obj) {
            return Kind::Struct;
        }
        Kind::Plain
    }

    /// Schemas that map to an existing / structural type and don't need their own item.
    fn plain(&mut self, obj: &Obj, ptr: &str, hint: &str) -> Ty {
        if let Some((key, bs)) = branches(obj) {
            if bs.len() == 1 {
                return self.ty_for(&bs[0], &format!("{ptr}/{key}/0"), hint);
            }
        }
        if let Some(Value::Array(a)) = obj.get("allOf") {
            if a.len() == 1 {
                return self.ty_for(&a[0], &format!("{ptr}/allOf/0"), hint);
            }
        }
        let t = obj.get("type").and_then(Value::as_str);
        if t == Some("array")
            || (t.is_none() && (obj.contains_key("items") || obj.contains_key("prefixItems")))
        {
            return self.array(obj, ptr, hint);
        }
        if t == Some("object")
            || (t.is_none() && (obj.contains_key("additionalProperties") || obj.contains_key("properties")))
        {
            return match obj.get("additionalProperties") {
                Some(v @ Value::Object(_)) => {
                    let inner = self.ty_for(v, &format!("{ptr}/additionalProperties"), &format!("{hint}Value"));
                    Ty::Map(Box::new(inner))
                }
                _ => Ty::JsonMap,
            };
        }
        self.prim(obj)
    }

    fn array(&mut self, obj: &Obj, ptr: &str, hint: &str) -> Ty {
        let items_is_schema = matches!(obj.get("items"), Some(Value::Object(_)));
        let tuple = if let (Some(Value::Array(p)), false) = (obj.get("prefixItems"), items_is_schema) {
            Some(("prefixItems", p))
        } else if let Some(Value::Array(p)) = obj.get("items") {
            Some(("items", p))
        } else {
            None
        };
        if let Some((key, items)) = tuple {
            let mut tys = vec![];
            for (i, s) in items.iter().enumerate() {
                tys.push(self.ty_for(s, &format!("{ptr}/{key}/{i}"), &format!("{hint}Item{i}")));
            }
            return Ty::Tuple(tys);
        }
        let elem = match obj.get("items") {
            Some(v @ Value::Object(_)) => self.ty_for(v, &format!("{ptr}/items"), &format!("{hint}Item")),
            _ => Ty::Value,
        };
        if obj.get("uniqueItems") == Some(&Value::Bool(true)) && self.set_type.is_some() {
            Ty::Set(Box::new(elem))
        } else {
            Ty::Vec(Box::new(elem))
        }
    }

    fn prim(&mut self, obj: &Obj) -> Ty {
        let t = obj.get("type").and_then(Value::as_str);
        let fmt = obj.get("format").and_then(Value::as_str);
        let string_like = t == Some("string")
            || (t.is_none() && (matches!(obj.get("const"), Some(Value::String(_))) || fmt.is_some()));
        if string_like {
            if let Some(f) = fmt {
                if let Some(ty) = self.find_override(|k| matches!(k, OverrideKey::Format(x) if x == f)) {
                    return ty;
                }
            }
            return Ty::Prim("::std::string::String");
        }
        match t {
            Some("integer") => Ty::Prim(int_ty(obj)),
            Some("number") => Ty::Prim(if fmt == Some("float") { "f32" } else { "f64" }),
            Some("boolean") => Ty::Prim("bool"),
            Some("null") => Ty::Prim("()"),
            Some(_) => Ty::Value,
            None => match obj.get("const") {
                Some(Value::Bool(_)) => Ty::Prim("bool"),
                Some(Value::Number(n)) if n.is_i64() || n.is_u64() => Ty::Prim("i64"),
                Some(Value::Number(_)) => Ty::Prim("f64"),
                _ => Ty::Value,
            },
        }
    }

    /// Inline schema that needs its own item: generate once, reuse by name afterwards.
    fn inline_named(&mut self, schema: &Value, ptr: &str, hint: &str) -> Ty {
        let key = canon_key(schema);
        if let Some(t) = self.dedupe.get(&key) {
            return t.clone();
        }
        let obj = schema.as_object().expect("checked by caller");
        let base = obj
            .get("title")
            .and_then(Value::as_str)
            .map(|t| pascal(t, "T"))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| hint.to_string());
        let name = self.alloc_name(base);
        if let Some(t) = self.type_override(&name, ptr) {
            self.dedupe.insert(key, t.clone());
            return t;
        }
        let ty = Ty::Named(name.clone());
        self.dedupe.insert(key, ty.clone());
        self.defined.insert(name.clone());
        self.define_named(&name, schema, ptr);
        ty
    }

    // ------------------------------------------------------------------ items

    fn define_named(&mut self, name: &str, schema: &Value, ptr: &str) {
        let obj = match schema {
            Value::Object(o) => o,
            Value::Bool(_) => {
                self.push(name, None, ItemKind::Alias(Ty::Value));
                return;
            }
            _ => {
                self.err(format!("expected a schema object at {ptr}"));
                return;
            }
        };
        let doc = description(obj);

        if let Some(stripped) = strip_null(obj) {
            let inner = self.ty_for(&stripped, ptr, &format!("{name}Inner"));
            self.push(name, doc, ItemKind::Alias(inner.option()));
            return;
        }
        if let Some(expanded) = expand_multitype(obj) {
            self.define_named(name, &expanded, ptr);
            return;
        }
        if let Some(why) = unsupported(obj) {
            let note = self.fail(ptr, name, why);
            self.push(name, Some(note), ItemKind::Alias(Ty::Value));
            return;
        }
        if let Some(r) = obj.get("$ref").and_then(Value::as_str) {
            let t = self.ty_for_ref(r, ptr, name);
            self.push(name, doc, ItemKind::Alias(t));
            return;
        }
        match self.kind(obj) {
            Kind::Enum => self.define_enum(name, obj, ptr, doc),
            Kind::OneOf => self.define_oneof(name, obj, ptr, doc),
            Kind::AllOf => match self.merge_all_of(obj) {
                Ok(merged) => {
                    if let Value::Object(m) = &merged {
                        let mut m = m.clone();
                        if m.get("description").is_none() {
                            if let Some(d) = &doc {
                                m.insert("description".into(), Value::String(d.clone()));
                            }
                        }
                        self.define_named(name, &Value::Object(m), ptr);
                    }
                }
                Err(e) => {
                    let note = self.fail(ptr, name, &e);
                    self.push(name, Some(note), ItemKind::Alias(Ty::Value));
                }
            },
            Kind::Struct => self.define_struct(name, obj, ptr, doc),
            Kind::Plain => {
                let t = self.plain(obj, ptr, name);
                self.push(name, doc, ItemKind::Alias(t));
            }
        }
    }

    fn merge_all_of(&mut self, obj: &Obj) -> Result<Value, String> {
        fn collect<'a>(
            root: &'a Value,
            schema: &'a Value,
            out: &mut Vec<&'a Obj>,
            depth: usize,
        ) -> Result<(), String> {
            if depth > 64 {
                return Err("`allOf` nesting is too deep".into());
            }
            let Value::Object(o) = schema else { return Ok(()) };
            if let Some(r) = o.get("$ref").and_then(Value::as_str) {
                let (t, _) = resolve(root, r)?;
                collect(root, t, out, depth + 1)?;
            }
            if let Some(Value::Array(a)) = o.get("allOf") {
                for s in a {
                    collect(root, s, out, depth + 1)?;
                }
            }
            out.push(o);
            Ok(())
        }

        let root = self.root.clone();
        let mut parts: Vec<&Obj> = vec![];
        let self_schema = Value::Object(obj.clone());
        collect(&root, &self_schema, &mut parts, 0)?;

        let mut props = Obj::new();
        let mut required: Vec<Value> = vec![];
        let mut desc: Option<Value> = None;
        for o in &parts {
            if let Some(Value::Object(p)) = o.get("properties") {
                for (k, v) in p {
                    match props.get(k) {
                        Some(existing) if existing != v => {
                            return Err(format!(
                                "`allOf` branches define property `{k}` differently, so they can't be merged into one struct"
                            ))
                        }
                        Some(_) => {}
                        None => {
                            props.insert(k.clone(), v.clone());
                        }
                    }
                }
            }
            if let Some(Value::Array(r)) = o.get("required") {
                for v in r {
                    if !required.contains(v) {
                        required.push(v.clone());
                    }
                }
            }
            if desc.is_none() {
                desc = o.get("description").cloned();
            }
        }
        if props.is_empty() {
            let shapes: Vec<&&Obj> = parts
                .iter()
                .filter(|o| {
                    ["type", "enum", "oneOf", "anyOf", "const", "items"]
                        .iter()
                        .any(|k| o.contains_key(*k))
                })
                .collect();
            return match shapes.len() {
                1 => {
                    let mut m = (**shapes[0]).clone();
                    m.remove("allOf");
                    m.remove("$ref");
                    Ok(Value::Object(m))
                }
                _ => Err("`allOf` combines several non-object schemas".into()),
            };
        }
        let mut m = Obj::new();
        m.insert("type".into(), Value::String("object".into()));
        m.insert("properties".into(), Value::Object(props));
        m.insert("required".into(), Value::Array(required));
        if let Some(d) = desc {
            m.insert("description".into(), d);
        }
        Ok(Value::Object(m))
    }

    fn define_struct(&mut self, name: &str, obj: &Obj, ptr: &str, doc: Option<String>) {
        let mut fields = self.build_fields(name, obj, ptr, &[], true);
        let addl = obj.get("additionalProperties");
        let mut flatten_map = false;
        if let Some(v @ Value::Object(_)) = addl {
            let t = self.ty_for(v, &format!("{ptr}/additionalProperties"), &format!("{name}Value"));
            fields.push(Field {
                wire: String::new(),
                rust: "additional_properties".into(),
                ty: Ty::Map(Box::new(t)),
                doc: Some("Additional properties not listed in the schema.".into()),
                serde: vec![quote!(flatten)],
                attrs: vec![],
                default_fn: None,
            });
            flatten_map = true;
        }
        let deny = match self.deny_unknown {
            Some(b) => b,
            None => addl == Some(&Value::Bool(false)),
        } && !flatten_map;
        self.push(name, doc, ItemKind::Struct { fields, deny_unknown: deny });
    }

    fn build_fields(
        &mut self,
        owner: &str,
        obj: &Obj,
        ptr: &str,
        exclude: &[String],
        patchable: bool,
    ) -> Vec<Field> {
        let mut out = vec![];
        let Some(Value::Object(props)) = obj.get("properties") else { return out };
        let required: HashSet<&str> = obj
            .get("required")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let mut used_names = HashSet::new();
        for (key, sch) in props {
            if exclude.iter().any(|e| e == key) {
                continue;
            }
            let pptr = format!("{ptr}/properties/{}", esc(key));
            let is_required = required.contains(key.as_str());
            out.push(self.make_field(owner, key, sch, &pptr, is_required, None, patchable, true, &mut used_names));
        }
        out
    }

    /// One struct field. `key` is the wire name; `serialize = false` marks it `skip_serializing`.
    #[allow(clippy::too_many_arguments)]
    fn make_field(
        &mut self,
        owner: &str,
        key: &str,
        sch: &Value,
        pptr: &str,
        is_required: bool,
        doc_override: Option<String>,
        patchable: bool,
        serialize: bool,
        used_names: &mut HashSet<String>,
    ) -> Field {
        let rust0 = unique(used_names, snake(key));
        let fp = if patchable { self.field_patch(owner, key, &rust0) } else { FieldPatch::default() };
        let rust = fp.name.clone().unwrap_or_else(|| rust0.clone());

        let ov = if patchable {
            self.find_override(|k| {
                matches!(k, OverrideKey::Field { ty, field }
                    if ty == owner && (field == key || *field == rust0))
            })
        } else {
            None
        };
        let forced = fp.ty.clone().map(Ty::Ext).or(ov);
        let overridden = forced.is_some();
        let hint = format!("{owner}{}", pascal(key, "T"));
        let mut ty = match forced {
            Some(t) => t,
            None => self.ty_for(sch, pptr, &hint),
        };

        let mut serde: Vec<proc_macro2::TokenStream> = vec![];
        if rust != key {
            serde.push(quote!(rename = #key));
        }
        let mut default_fn = None;
        let mut auto_skip: Option<String> = None;
        // A whole-field override is taken as-is: no Option wrapping, no automatic attributes.
        if !overridden && !is_required {
            let schema_default = sch.get("default").filter(|d| !d.is_null());
            if fp.default.is_some() {
                // user supplied `default` in the patch: keep `T` as is
            } else if let Some(d) = schema_default {
                self.default_counter += 1;
                let fn_name = format!("__schema_default_{}_{}", self.default_counter, snake(owner));
                serde.push(quote!(default = #fn_name));
                default_fn = Some(DefaultFn { fn_name, json: d.to_string() });
            } else {
                ty = ty.option();
                auto_skip = Some("::std::option::Option::is_none".to_string());
            }
        }
        if !serialize {
            auto_skip = None;
            serde.push(quote!(skip_serializing));
        }
        let skip = match &fp.skip {
            Some(SkipPatch::Off) => None,
            Some(SkipPatch::Path(p)) => Some(path_string(p)),
            None => auto_skip,
        };
        if let Some(s) = skip {
            serde.push(quote!(skip_serializing_if = #s));
        }
        if let Some(w) = &fp.with {
            let s = path_string(w);
            serde.push(quote!(with = #s));
        }
        match &fp.default {
            Some(DefaultPatch::Std) => serde.push(quote!(default)),
            Some(DefaultPatch::Path(p)) => {
                let s = path_string(p);
                serde.push(quote!(default = #s));
            }
            None => {}
        }

        let mut doc = doc_override.or_else(|| sch.get("description").and_then(Value::as_str).map(str::to_owned));
        if sch.get("deprecated") == Some(&Value::Bool(true)) {
            doc = Some(match doc {
                Some(d) => format!("{d}\n\n**Deprecated.**"),
                None => "**Deprecated.**".into(),
            });
        }
        Field { wire: key.to_string(), rust, ty, doc, serde, attrs: fp.attrs.clone(), default_fn }
    }

    // ------------------------------------------------------------------ swagger operations

    /// One operation => a request struct (`get::Vote`) and, when the success response has a
    /// schema, a `VoteResponse` alias / type, all inside the HTTP-method module.
    fn define_op(&mut self, op: &Op) {
        let prefix = pascal(&op.method, "M");
        self.cur_module = Some(op.method.clone());
        self.cur_prefix = prefix.clone();

        let name = self.alloc_name(format!("{prefix}{}", op.name));
        let ptr = format!("#/paths/{}/{}", esc(&op.path), op.method);
        if self.type_override(&name, &ptr).is_some() {
            self.cur_module = None;
            return;
        }
        self.defined.insert(name.clone());

        let mut used = HashSet::new();
        let mut fields = vec![];
        for p in &op.params {
            let key = if p.loc == "body" { "body".to_string() } else { p.name.clone() };
            let pptr = format!("{ptr}/parameters/{}", esc(&p.name));
            // `serde` only writes query parameters, so `.query(&request)` does the right thing
            let serialize = p.loc == "query" || self.serialize_all;
            fields.push(self.make_field(
                &name, &key, &p.schema, &pptr, p.required, p.doc.clone(), true, serialize, &mut used,
            ));
        }
        let method = op.method.to_uppercase();
        let doc = match &op.doc {
            Some(d) => format!("{d}\n\n`{method} {}`", op.path),
            None => format!("`{method} {}`", op.path),
        };
        self.push(&name, Some(doc), ItemKind::Struct { fields, deny_unknown: false });
        self.items.last_mut().expect("just pushed").op = Some((method.clone(), op.path.clone()));
        let request_idx = self.items.len() - 1;
        self.items[request_idx].op = Some((method.clone(), op.path.clone()));

        if let Some((code, schema)) = &op.response {
            let hint = format!("{name}Response");
            let rptr = format!("{ptr}/responses/{code}/schema");
            let ty = self.ty_for(schema, &rptr, &hint);
            self.items[request_idx].response = Some(ty.clone());
            let already_named = matches!(&ty, Ty::Named(n) if *n == hint);
            if !already_named {
                let alias = self.alloc_name(hint);
                let doc = format!("Success ({code}) response of `{method} {}`.", op.path);
                self.push(&alias, Some(doc), ItemKind::Alias(ty));
            }
        }
        self.cur_module = None;
    }

    // ------------------------------------------------------------------ enums

    fn define_enum(&mut self, name: &str, obj: &Obj, ptr: &str, doc: Option<String>) {
        let vals = obj.get("enum").and_then(Value::as_array).cloned().unwrap_or_default();
        let names: Option<Vec<String>> = ["x-enum-varnames", "x-enumNames", "x-enum-names"]
            .iter()
            .find_map(|k| obj.get(*k).and_then(Value::as_array))
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect());
        let entries = vals
            .into_iter()
            .enumerate()
            .map(|(i, v)| (v, names.as_ref().and_then(|n| n.get(i).cloned()), None))
            .collect();
        self.build_unit_enum(name, doc, entries, ptr);
    }

    /// Unit-only enum from `(value, variant name, doc)` entries: strings => string enum,
    /// integers => `#[repr(..)]` enum.
    fn build_unit_enum(
        &mut self,
        name: &str,
        doc: Option<String>,
        entries: Vec<(Value, Option<String>, Option<String>)>,
        ptr: &str,
    ) {
        let all_str = entries.iter().all(|(v, _, _)| v.is_string());
        let all_int = entries.iter().all(|(v, _, _)| int_of(v).is_some());
        let mut seen = HashSet::new();
        let mut variants = vec![];

        if all_str {
            for (v, explicit, vdoc) in &entries {
                let s = v.as_str().unwrap();
                let base = explicit
                    .as_ref()
                    .map(|n| pascal(n, "V"))
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| {
                        let p = pascal(s, "V");
                        if p.is_empty() { "Empty".to_string() } else { p }
                    });
                let vname = unique(&mut seen, base);
                variants.push(Variant {
                    name: vname,
                    wire: Some(s.to_string()),
                    doc: vdoc.clone(),
                    data: VData::Unit,
                });
            }
            self.explain(name, format!("string enum with {} variants", variants.len()));
            self.push(name, doc, ItemKind::Enum { kind: EnumKind::Str, variants });
        } else if all_int {
            let values: Vec<i128> = entries.iter().map(|(v, _, _)| int_of(v).unwrap()).collect();
            for ((_, explicit, vdoc), n) in entries.iter().zip(&values) {
                let base = explicit
                    .as_ref()
                    .map(|e| pascal(e, "V"))
                    .filter(|e| !e.is_empty())
                    .unwrap_or_else(|| if *n < 0 { format!("VNeg{}", -n) } else { format!("V{n}") });
                let vname = unique(&mut seen, base);
                variants.push(Variant { name: vname, wire: None, doc: vdoc.clone(), data: VData::Unit });
            }
            let repr = self
                .patches
                .iter_mut()
                .find(|p| p.ty == name)
                .and_then(|p| {
                    p.used = true;
                    p.repr.as_ref().map(|r| r.to_string())
                })
                .unwrap_or_else(|| repr_for(&values).to_string());
            self.explain(name, format!("integer enum, `#[repr({repr})]`, {} variants", variants.len()));
            self.push(name, doc, ItemKind::Enum { kind: EnumKind::Repr { repr, values }, variants });
        } else {
            let note = self.fail(
                ptr,
                name,
                "enum mixes value types (strings, numbers, ...); there is no single Rust enum representation for it",
            );
            self.push(name, Some(note), ItemKind::Alias(Ty::Value));
        }
    }

    fn define_oneof(&mut self, name: &str, obj: &Obj, ptr: &str, doc: Option<String>) {
        let root = self.root.clone();
        let (key, arr) = branches(obj).expect("checked by kind()");

        let mut brs: Vec<Br> = vec![];
        for (i, raw) in arr.iter().enumerate() {
            let mut res = raw;
            let mut ref_name = None;
            let mut rptr = format!("{ptr}/{key}/{i}");
            for _ in 0..16 {
                let Some(r) = res.get("$ref").and_then(Value::as_str) else { break };
                match resolve(&root, r) {
                    Ok((t, tp)) => {
                        if ref_name.is_none() {
                            ref_name = self.def_names.get(&tp).cloned();
                        }
                        res = t;
                        rptr = tp;
                    }
                    Err(e) => {
                        self.err(format!("at {rptr}: {e}"));
                        break;
                    }
                }
            }
            brs.push(Br { raw, res, ref_name, rptr });
        }

        // Every branch is a constant: a (string or integer) enum with optional titles.
        if brs.iter().all(|b| b.res.get("const").map_or(false, |c| !c.is_null())) {
            let entries = brs
                .iter()
                .map(|b| {
                    (
                        b.res["const"].clone(),
                        b.res.get("title").and_then(Value::as_str).map(str::to_owned),
                        b.res.get("description").and_then(Value::as_str).map(str::to_owned),
                    )
                })
                .collect();
            self.build_unit_enum(name, doc, entries, ptr);
            return;
        }

        let all_obj = brs.iter().all(|b| is_objectish(b.res));
        let discs: Vec<Vec<(String, String)>> = brs.iter().map(|b| disc_props(b.res)).collect();
        let any_disc = discs.iter().any(|d| !d.is_empty());

        let plan = match self.find_hint(name) {
            Some(Hint::Untagged) => Plan::Untagged,
            Some(Hint::Internal { tag }) => Plan::Internal { tag },
            Some(Hint::Adjacent { tag, content }) => Plan::Adjacent { tag, content },
            None => {
                if !any_disc {
                    if all_obj {
                        self.warnings.push(format!(
                            "`{name}` ({ptr}): the object variants have no discriminator property, so it was generated \
                             as `#[serde(untagged)]` (tried in schema order). If that is wrong, force a representation with \
                             `overrides {{ {name} = internal(tag = \"..\") }}` or `adjacent(tag = \"..\", content = \"..\")`."
                        ));
                    }
                    Plan::Untagged
                } else if !all_obj {
                    let kinds: Vec<String> = brs
                        .iter()
                        .filter(|b| !is_objectish(b.res))
                        .map(|b| type_variant_name(b.res, 0).to_lowercase())
                        .collect();
                    let note = self.fail(
                        ptr,
                        name,
                        &format!(
                            "some variants carry a discriminator property but others are not objects ({}); serde can't tag those together",
                            kinds.join(", ")
                        ),
                    );
                    self.push(name, Some(note), ItemKind::Alias(Ty::Value));
                    return;
                } else {
                    let tag = discs[0]
                        .iter()
                        .map(|(k, _)| k)
                        .find(|k| discs.iter().all(|d| d.iter().any(|(kk, _)| kk == *k)))
                        .cloned();
                    match tag {
                        None => {
                            let mut keys: Vec<String> = vec![];
                            for d in &discs {
                                for (k, _) in d {
                                    if !keys.contains(k) {
                                        keys.push(k.clone());
                                    }
                                }
                            }
                            let list = keys.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", ");
                            let note = self.fail(
                                ptr,
                                name,
                                &format!("variants have inconsistent tag keys ({list}); serde needs one shared tag key"),
                            );
                            self.push(name, Some(note), ItemKind::Alias(Ty::Value));
                            return;
                        }
                        Some(tag) => match adjacent_content_key(&brs, &tag) {
                            Some(content) => Plan::Adjacent { tag, content },
                            None => Plan::Internal { tag },
                        },
                    }
                }
            }
        };

        let mut seen = HashSet::new();
        let mut variants: Vec<Variant> = vec![];
        let tag_of = |b: &Br, tag: &str| -> Option<String> {
            disc_props(b.res).into_iter().find(|(k, _)| k == tag).map(|(_, v)| v)
        };

        for (i, b) in brs.iter().enumerate() {
            let vdoc = b
                .res
                .get("description")
                .or_else(|| b.raw.get("description"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            let title = b.res.get("title").and_then(Value::as_str).map(|t| pascal(t, "V")).filter(|s| !s.is_empty());
            match &plan {
                Plan::Internal { tag } | Plan::Adjacent { tag, .. } => {
                    let wire = tag_of(b, tag);
                    let base = wire
                        .as_ref()
                        .map(|w| pascal(w, "V"))
                        .filter(|s| !s.is_empty())
                        .or(title)
                        .or_else(|| b.ref_name.clone())
                        .unwrap_or_else(|| format!("Variant{i}"));
                    let vname = unique(&mut seen, base);
                    let owner = format!("{name}{vname}");
                    let data = if let Some(t) = self.variant_override(name, wire.as_deref(), &vname) {
                        VData::Newtype(t)
                    } else if let Plan::Adjacent { content, .. } = &plan {
                        match b.res.get("properties").and_then(|p| p.get(content.as_str())) {
                            Some(cs) => {
                                let cptr = format!("{}/properties/{}", b.rptr, esc(content));
                                VData::Newtype(self.ty_for(cs, &cptr, &owner))
                            }
                            None => VData::Unit,
                        }
                    } else if let Value::Object(ro) = b.res {
                        let fields = self.build_fields(&owner, ro, &b.rptr, &[tag.clone()], false);
                        if fields.is_empty() { VData::Unit } else { VData::Struct(fields) }
                    } else {
                        VData::Unit
                    };
                    variants.push(Variant { name: vname, wire, doc: vdoc, data });
                }
                Plan::Untagged => {
                    let base = title
                        .or_else(|| b.ref_name.clone())
                        .unwrap_or_else(|| type_variant_name(b.res, i));
                    let vname = unique(&mut seen, base);
                    let data = if let Some(t) = self.variant_override(name, None, &vname) {
                        VData::Newtype(t)
                    } else {
                        let ty = self.ty_for(b.raw, &format!("{ptr}/{key}/{i}"), &format!("{name}{vname}"));
                        VData::Newtype(ty)
                    };
                    variants.push(Variant { name: vname, wire: None, doc: vdoc, data });
                }
            }
        }

        let (kind, label) = match plan {
            Plan::Internal { tag } => {
                let l = format!("internally tagged (tag = \"{tag}\")");
                (EnumKind::Tagged { tag, content: None }, l)
            }
            Plan::Adjacent { tag, content } => {
                let l = format!("adjacently tagged (tag = \"{tag}\", content = \"{content}\")");
                (EnumKind::Tagged { tag, content: Some(content) }, l)
            }
            Plan::Untagged => (EnumKind::Untagged, "untagged (variants tried in schema order)".to_string()),
        };
        let names: Vec<&str> = variants.iter().map(|v| v.name.as_str()).collect();
        self.explain(name, format!("{label}; variants: {}", names.join(", ")));
        self.push(name, doc, ItemKind::Enum { kind, variants });
    }

    // ------------------------------------------------------------------ post-processing

    /// Insert `Box` where a type (transitively) contains itself without indirection, rename
    /// via patches, and report overrides / patches that matched nothing.
    pub fn finish(&mut self) {
        // --- Box recursion
        let mut graph: HashMap<String, Vec<String>> = HashMap::new();
        for it in &self.items {
            let mut deps = vec![];
            for ty in item_tys(it) {
                ty.inline_names(&mut deps);
            }
            graph.insert(it.base.clone(), deps);
        }
        fn reaches(graph: &HashMap<String, Vec<String>>, from: &str, target: &str) -> bool {
            let mut stack = vec![from.to_string()];
            let mut seen = HashSet::new();
            while let Some(n) = stack.pop() {
                if n == target {
                    return true;
                }
                if !seen.insert(n.clone()) {
                    continue;
                }
                if let Some(ds) = graph.get(&n) {
                    stack.extend(ds.iter().cloned());
                }
            }
            false
        }
        for it in &mut self.items {
            if matches!(it.kind, ItemKind::Alias(_)) {
                continue;
            }
            let owner = it.base.clone();
            for ty in item_tys_mut(it) {
                let mut names = vec![];
                ty.inline_names(&mut names);
                let to_box: Vec<String> = names.into_iter().filter(|n| reaches(&graph, n, &owner)).collect();
                if !to_box.is_empty() {
                    let taken = std::mem::replace(ty, Ty::Value);
                    *ty = taken.box_names(&to_box);
                }
            }
        }

        // --- renames
        let bases: HashSet<String> = self.items.iter().map(|i| i.base.clone()).collect();
        let mut finals: HashMap<(Option<String>, String), String> = HashMap::new();
        for p in &mut self.patches {
            if bases.contains(&p.ty) {
                p.used = true;
            }
            if let Some(r) = &p.rename {
                self.renames.insert(p.ty.clone(), r.clone());
            }
        }
        for b in &bases {
            let f = self.final_name(b);
            let scope = self.module_of.get(b).cloned();
            if let Some(other) = finals.insert((scope, f.clone()), b.clone()) {
                self.errors.push(syn::Error::new(
                    self.schema_span,
                    format!("generated types `{other}` and `{b}` would both be named `{f}`; rename one with `patch {{ .. {{ name = \"..\" }} }}`"),
                ));
            }
        }

        // --- module renames (`modules { get = get2 }`)
        let present: HashSet<String> = self.module_of.values().cloned().collect();
        let mut seen_names: HashMap<String, String> = HashMap::new();
        for m in &mut self.modules {
            m.used = present.contains(&m.key);
            if !m.used {
                self.errors.push(syn::Error::new(
                    m.span,
                    format!("unused module rename: the document has no `{}` operations", m.key),
                ));
            }
        }
        for key in METHODS.iter().filter(|k| present.contains(**k)) {
            let n = self.module_name(key);
            if let Some(prev) = seen_names.insert(n.clone(), key.to_string()) {
                self.errors.push(syn::Error::new(
                    self.schema_span,
                    format!("modules `{prev}` and `{key}` would both be named `{n}`"),
                ));
            }
        }

        // --- unused overrides / patches
        let mut known: Vec<&String> = bases.iter().collect();
        known.sort();
        let known = known.iter().take(25).map(|s| s.as_str()).collect::<Vec<_>>().join(", ");
        for o in &self.overrides {
            if o.used {
                continue;
            }
            let what = match &o.key {
                OverrideKey::Type(n) => format!("no type named `{n}` in the schema"),
                OverrideKey::Pointer(p) => format!("nothing at JSON pointer \"{p}\" was visited"),
                OverrideKey::Format(f) => format!("no string schema with format \"{f}\" was found"),
                OverrideKey::Field { ty, field } => format!("no field `{field}` on a generated struct `{ty}`"),
                OverrideKey::Variant { ty, variant } => format!("no variant \"{variant}\" on a generated enum `{ty}`"),
            };
            self.errors.push(syn::Error::new(
                o.span,
                format!("unused override: {what}\n  generated types: {known}"),
            ));
        }
        for p in &self.patches {
            if !p.used {
                self.errors.push(syn::Error::new(
                    p.span,
                    format!("unused patch: no generated type named `{}`\n  generated types: {known}", p.ty),
                ));
                continue;
            }
            for f in &p.fields {
                if !f.used {
                    self.errors.push(syn::Error::new(
                        f.span,
                        format!("unused patch: `{}` has no field `{}`", p.ty, f.field),
                    ));
                }
            }
        }
        for (n, span, used) in &self.explain {
            if !used {
                self.errors.push(syn::Error::new(*span, format!("`explain`: no enum named `{n}` was generated")));
            }
        }
    }

    /// Name of a generated type as written in the output (inside its module, if it has one).
    pub fn final_name(&self, base: &str) -> String {
        self.renames
            .get(base)
            .or_else(|| self.locals.get(base))
            .cloned()
            .unwrap_or_else(|| base.to_string())
    }

    /// Module (HTTP method key) a generated type lives in, if any.
    pub fn module_key_of(&self, base: &str) -> Option<&str> {
        self.module_of.get(base).map(String::as_str)
    }

    /// Output name of the module for an HTTP method (after `modules { .. }` renames).
    pub fn module_name(&self, key: &str) -> String {
        self.modules
            .iter()
            .find(|m| m.key == key)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| key.to_string())
    }

    /// HTTP-method modules that have content, in a fixed order.
    pub fn module_keys(&self) -> Vec<&'static str> {
        let present: HashSet<&String> = self.module_of.values().collect();
        METHODS.iter().copied().filter(|k| present.contains(&k.to_string())).collect()
    }
}

fn int_ty(obj: &Obj) -> &'static str {
    match obj.get("format").and_then(Value::as_str) {
        Some("int8") => "i8",
        Some("int16") => "i16",
        Some("int32") => "i32",
        Some("int64") => "i64",
        Some("uint8") => "u8",
        Some("uint16") => "u16",
        Some("uint32") => "u32",
        Some("uint64") | Some("uint") => "u64",
        _ => {
            if obj.get("minimum").and_then(Value::as_f64).map_or(false, |m| m >= 0.0) {
                "u64"
            } else {
                "i64"
            }
        }
    }
}

/// For `{tag: const, <content>: ...}` shaped variants: the shared content key, if conventional.
fn adjacent_content_key(brs: &[Br], tag: &str) -> Option<String> {
    let mut content: Option<String> = None;
    for b in brs {
        let props = b.res.get("properties")?.as_object()?;
        let others: Vec<&String> = props.keys().filter(|k| k.as_str() != tag).collect();
        match others.as_slice() {
            [] => {}
            [k] => match &content {
                None => content = Some((*k).clone()),
                Some(c) if c == *k => {}
                Some(_) => return None,
            },
            _ => return None,
        }
    }
    content.filter(|c| CONTENT_KEYS.contains(&c.as_str()))
}

fn item_tys(it: &Item) -> Vec<&Ty> {
    let mut out = vec![];
    match &it.kind {
        ItemKind::Struct { fields, .. } => out.extend(fields.iter().map(|f| &f.ty)),
        ItemKind::Enum { variants, .. } => {
            for v in variants {
                match &v.data {
                    VData::Unit => {}
                    VData::Newtype(t) => out.push(t),
                    VData::Struct(fs) => out.extend(fs.iter().map(|f| &f.ty)),
                }
            }
        }
        ItemKind::Alias(t) => out.push(t),
    }
    out
}

fn item_tys_mut(it: &mut Item) -> Vec<&mut Ty> {
    let mut out = vec![];
    match &mut it.kind {
        ItemKind::Struct { fields, .. } => out.extend(fields.iter_mut().map(|f| &mut f.ty)),
        ItemKind::Enum { variants, .. } => {
            for v in variants {
                match &mut v.data {
                    VData::Unit => {}
                    VData::Newtype(t) => out.push(t),
                    VData::Struct(fs) => out.extend(fs.iter_mut().map(|f| &mut f.ty)),
                }
            }
        }
        ItemKind::Alias(t) => out.push(t),
    }
    out
}

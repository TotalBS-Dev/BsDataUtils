//! Intermediate representation between the schema walk and code emission.

use syn::{Attribute, Type};

#[derive(Clone)]
pub enum Ty {
    /// `serde_json::Value`
    Value,
    /// `serde_json::Map<String, Value>`
    JsonMap,
    /// A primitive written as a type string, e.g. `"i64"`.
    Prim(&'static str),
    /// A generated type, by *base* name (before any `patch { X { name = ".." } }` rename).
    Named(String),
    /// A user-supplied type (override).
    Ext(Type),
    Option(Box<Ty>),
    Boxed(Box<Ty>),
    Vec(Box<Ty>),
    Set(Box<Ty>),
    Map(Box<Ty>),
    Tuple(Vec<Ty>),
}

impl Ty {
    pub fn option(self) -> Ty {
        match self {
            Ty::Option(_) => self, // never produce Option<Option<_>>
            other => Ty::Option(Box::new(other)),
        }
    }

    /// Named types reachable without heap indirection (used for `Box` insertion).
    pub fn inline_names(&self, out: &mut Vec<String>) {
        match self {
            Ty::Named(n) => out.push(n.clone()),
            Ty::Option(t) => t.inline_names(out),
            Ty::Tuple(ts) => ts.iter().for_each(|t| t.inline_names(out)),
            _ => {}
        }
    }

    pub fn box_names(self, names: &[String]) -> Ty {
        match self {
            Ty::Named(n) if names.contains(&n) => Ty::Boxed(Box::new(Ty::Named(n))),
            Ty::Option(t) => Ty::Option(Box::new(t.box_names(names))),
            Ty::Tuple(ts) => Ty::Tuple(ts.into_iter().map(|t| t.box_names(names)).collect()),
            other => other,
        }
    }
}

pub struct DefaultFn {
    pub fn_name: String,
    pub json: String,
}

pub struct Field {
    pub wire: String,
    pub rust: String,
    pub ty: Ty,
    pub doc: Option<String>,
    /// Contents of `#[serde(...)]`, one entry per attribute argument.
    pub serde: Vec<proc_macro2::TokenStream>,
    pub attrs: Vec<Attribute>,
    pub default_fn: Option<DefaultFn>,
}

pub enum VData {
    Unit,
    Newtype(Ty),
    Struct(Vec<Field>),
}

pub struct Variant {
    pub name: String,
    /// Wire name for tagged / string enums.
    pub wire: Option<String>,
    pub doc: Option<String>,
    pub data: VData,
}

pub enum EnumKind {
    /// Unit-only, serialized as strings.
    Str,
    /// Unit-only, serialized as integers via `serde_repr`.
    Repr { repr: String, values: Vec<i128> },
    /// `tag` only => internally tagged, `tag` + `content` => adjacently tagged.
    Tagged { tag: String, content: Option<String> },
    Untagged,
}

pub enum ItemKind {
    Struct { fields: Vec<Field>, deny_unknown: bool },
    Enum { kind: EnumKind, variants: Vec<Variant> },
    Alias(Ty),
}

pub struct Item {
    /// Globally unique internal name (used as the key for overrides / patches).
    pub base: String,
    pub doc: Option<String>,
    pub kind: ItemKind,
    /// HTTP-method module this item lives in (`swagger!` operations), e.g. `"get"`.
    pub module: Option<String>,
    /// Name inside its module (`base` without the method prefix).
    pub local: String,
    /// `(METHOD, path)` for operation request structs.
    pub op: Option<(String, String)>,
    /// Success-response type of an operation request struct (`None` = no documented body).
    pub response: Option<Ty>,
}

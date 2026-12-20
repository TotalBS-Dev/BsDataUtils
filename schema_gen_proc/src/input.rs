//! Parsing of the `json_schema! { ... }` invocation.

use crate::names::pascal;
use proc_macro2::Span;
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{braced, bracketed, parenthesized, token, Attribute, Ident, LitBool, LitStr, Path, Token, Type};

pub enum Source {
    File(LitStr),
    Inline(LitStr),
}

#[derive(Clone)]
pub enum Hint {
    Adjacent { tag: String, content: String },
    Internal { tag: String },
    Untagged,
}

#[derive(Clone)]
pub enum OverrideVal {
    Ty(Type),
    Raw,
    Hint(Hint),
}

#[derive(Clone, PartialEq)]
pub enum OverrideKey {
    /// `Server = ...` (by generated/def name, normalized to PascalCase)
    Type(String),
    /// `"#/properties/timeout" = ...`
    Pointer(String),
    /// `format "uuid" = ...`
    Format(String),
    /// `Config.mode = ...`
    Field { ty: String, field: String },
    /// `Event.variant("click") = ...`
    Variant { ty: String, variant: String },
}

pub struct Override {
    pub key: OverrideKey,
    pub val: OverrideVal,
    pub span: Span,
    pub used: bool,
}

#[derive(Clone)]
pub enum SkipPatch {
    Off,
    Path(Path),
}

#[derive(Clone)]
pub enum DefaultPatch {
    Std,
    Path(Path),
}

#[derive(Clone, Default)]
pub struct FieldPatch {
    pub name: Option<String>,
    pub ty: Option<Type>,
    pub skip: Option<SkipPatch>,
    pub with: Option<Path>,
    pub default: Option<DefaultPatch>,
    pub attrs: Vec<Attribute>,
}

pub struct FieldPatchEntry {
    pub field: String,
    pub patch: FieldPatch,
    pub span: Span,
    pub used: bool,
}

pub struct TypePatch {
    pub ty: String,
    pub span: Span,
    pub used: bool,
    pub derive: Vec<Path>,
    pub attrs: Vec<Attribute>,
    pub rename: Option<String>,
    pub serde_manual: bool,
    pub repr: Option<Ident>,
    pub fields: Vec<FieldPatchEntry>,
}

pub enum Lenient {
    No,
    All,
    Some(Vec<String>),
}

pub struct ModRename {
    pub key: String,
    pub name: String,
    pub span: Span,
    pub used: bool,
}

pub struct Input {
    pub src: Source,
    // swagger! only
    pub modules: Vec<ModRename>,
    pub paths: Option<bool>,
    pub request_derive: Vec<Path>,
    pub serialize_all_params: bool,
    pub derive: Option<Vec<Path>>,
    pub root: Option<String>,
    pub deny_unknown_fields: Option<bool>,
    pub lenient: Lenient,
    pub explain: Vec<(String, Span)>,
    pub map_type: Option<Path>,
    pub set_type: Option<Path>,
    pub overrides: Vec<Override>,
    pub patches: Vec<TypePatch>,
}

fn comma(input: ParseStream) -> syn::Result<()> {
    if input.peek(Token![,]) {
        input.parse::<Token![,]>()?;
        Ok(())
    } else if input.is_empty() {
        Ok(())
    } else {
        Err(input.error("expected `,`"))
    }
}

fn parse_path_list(input: ParseStream) -> syn::Result<Vec<Path>> {
    let content;
    bracketed!(content in input);
    Ok(Punctuated::<Path, Token![,]>::parse_terminated(&content)?
        .into_iter()
        .collect())
}

fn parse_attr_list(input: ParseStream) -> syn::Result<Vec<Attribute>> {
    let content;
    bracketed!(content in input);
    content.call(Attribute::parse_outer)
}

impl Parse for Input {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut src = None;
        let mut out = Input {
            src: Source::Inline(LitStr::new("", Span::call_site())),
            modules: vec![],
            paths: None,
            request_derive: vec![],
            serialize_all_params: false,
            derive: None,
            root: None,
            deny_unknown_fields: None,
            lenient: Lenient::No,
            explain: vec![],
            map_type: None,
            set_type: None,
            overrides: vec![],
            patches: vec![],
        };
        while !input.is_empty() {
            let key: Ident = input.parse()?;
            let k = key.to_string();
            match k.as_str() {
                "overrides" => {
                    let content;
                    braced!(content in input);
                    out.overrides.extend(parse_overrides(&content)?);
                }
                "patch" => {
                    let content;
                    braced!(content in input);
                    out.patches.extend(parse_patches(&content)?);
                }
                "modules" => {
                    let content;
                    braced!(content in input);
                    while !content.is_empty() {
                        let k: Ident = content.parse()?;
                        let key = k.to_string();
                        if !["get", "put", "post", "delete", "patch", "head", "options"].contains(&key.as_str()) {
                            return Err(syn::Error::new(
                                k.span(),
                                "expected an HTTP method: get, put, post, delete, patch, head or options",
                            ));
                        }
                        content.parse::<Token![=]>()?;
                        let name: Ident = Ident::parse_any(&content)?;
                        out.modules.push(ModRename {
                            key,
                            name: name.unraw().to_string(),
                            span: k.span(),
                            used: false,
                        });
                        comma(&content)?;
                    }
                }
                _ => {
                    input.parse::<Token![=]>()?;
                    match k.as_str() {
                        "schema" => src = Some(Source::File(input.parse()?)),
                        "schema_str" => src = Some(Source::Inline(input.parse()?)),
                        "derive" => out.derive = Some(parse_path_list(input)?),
                        "root" => out.root = Some(input.parse::<LitStr>()?.value()),
                        "deny_unknown_fields" => {
                            out.deny_unknown_fields = Some(input.parse::<LitBool>()?.value)
                        }
                        "lenient" => {
                            if input.peek(LitBool) {
                                out.lenient = if input.parse::<LitBool>()?.value {
                                    Lenient::All
                                } else {
                                    Lenient::No
                                };
                            } else {
                                let content;
                                bracketed!(content in input);
                                let names = Punctuated::<LitStr, Token![,]>::parse_terminated(&content)?;
                                out.lenient = Lenient::Some(
                                    names.iter().map(|l| pascal(&l.value(), "T")).collect(),
                                );
                            }
                        }
                        "explain" => {
                            if input.peek(LitStr) {
                                let l: LitStr = input.parse()?;
                                out.explain.push((pascal(&l.value(), "T"), l.span()));
                            } else {
                                let content;
                                bracketed!(content in input);
                                for l in Punctuated::<LitStr, Token![,]>::parse_terminated(&content)? {
                                    out.explain.push((pascal(&l.value(), "T"), l.span()));
                                }
                            }
                        }
                        "paths" => out.paths = Some(input.parse::<LitBool>()?.value),
                        "request_derive" => out.request_derive = parse_path_list(input)?,
                        "serialize_all_params" => out.serialize_all_params = input.parse::<LitBool>()?.value,
                        "map_type" => out.map_type = Some(input.parse()?),
                        "set_type" => out.set_type = Some(input.parse()?),
                        _ => {
                            return Err(syn::Error::new(
                                key.span(),
                                format!(
                                    "unknown option `{k}`; expected one of: schema, schema_str, derive, root, \
                                     deny_unknown_fields, lenient, explain, map_type, set_type, overrides, patch, \
                                     modules, paths, request_derive, serialize_all_params"
                                ),
                            ))
                        }
                    }
                }
            }
            comma(input)?;
        }
        out.src = src.ok_or_else(|| {
            syn::Error::new(Span::call_site(), "missing `schema = \"path\"` or `schema_str = \"...\"`")
        })?;
        Ok(out)
    }
}

fn parse_overrides(content: ParseStream) -> syn::Result<Vec<Override>> {
    let mut out = vec![];
    while !content.is_empty() {
        let span = content.span();
        let key = parse_override_key(content)?;
        content.parse::<Token![=]>()?;
        let val = parse_override_val(content)?;
        if matches!(val, OverrideVal::Hint(_)) && !matches!(key, OverrideKey::Type(_)) {
            return Err(syn::Error::new(
                span,
                "`adjacent(..)`, `internal(..)` and `untagged` hints can only be applied to a type name",
            ));
        }
        out.push(Override { key, val, span, used: false });
        comma(content)?;
    }
    Ok(out)
}

fn parse_override_key(content: ParseStream) -> syn::Result<OverrideKey> {
    if content.peek(LitStr) {
        return Ok(OverrideKey::Pointer(content.parse::<LitStr>()?.value()));
    }
    let name: Ident = content.parse()?;
    if name == "format" && content.peek(LitStr) {
        return Ok(OverrideKey::Format(content.parse::<LitStr>()?.value()));
    }
    let ty = pascal(&name.to_string(), "T");
    if content.peek(Token![.]) {
        content.parse::<Token![.]>()?;
        if content.peek(LitStr) {
            let field = content.parse::<LitStr>()?.value();
            return Ok(OverrideKey::Field { ty, field });
        }
        let id = Ident::parse_any(content)?;
        if id == "variant" && content.peek(token::Paren) {
            let inner;
            parenthesized!(inner in content);
            let variant = inner.parse::<LitStr>()?.value();
            return Ok(OverrideKey::Variant { ty, variant });
        }
        return Ok(OverrideKey::Field { ty, field: id.unraw().to_string() });
    }
    Ok(OverrideKey::Type(ty))
}

fn parse_override_val(content: ParseStream) -> syn::Result<OverrideVal> {
    if content.peek(Ident) {
        let fork = content.fork();
        let id: Ident = fork.parse()?;
        let name = id.to_string();
        let at_end = fork.is_empty() || fork.peek(Token![,]);
        match name.as_str() {
            "raw" if at_end => {
                content.parse::<Ident>()?;
                return Ok(OverrideVal::Raw);
            }
            "untagged" if at_end => {
                content.parse::<Ident>()?;
                return Ok(OverrideVal::Hint(Hint::Untagged));
            }
            "adjacent" | "internal" if fork.peek(token::Paren) => {
                content.parse::<Ident>()?;
                let inner;
                parenthesized!(inner in content);
                let mut tag = None;
                let mut c = None;
                while !inner.is_empty() {
                    let k: Ident = inner.parse()?;
                    inner.parse::<Token![=]>()?;
                    let v = inner.parse::<LitStr>()?.value();
                    match k.to_string().as_str() {
                        "tag" => tag = Some(v),
                        "content" => c = Some(v),
                        _ => return Err(syn::Error::new(k.span(), "expected `tag` or `content`")),
                    }
                    comma(&inner)?;
                }
                let tag = tag.ok_or_else(|| syn::Error::new(id.span(), "missing `tag = \"..\"`"))?;
                return if name == "adjacent" {
                    let content = c.ok_or_else(|| syn::Error::new(id.span(), "missing `content = \"..\"`"))?;
                    Ok(OverrideVal::Hint(Hint::Adjacent { tag, content }))
                } else {
                    Ok(OverrideVal::Hint(Hint::Internal { tag }))
                };
            }
            _ => {}
        }
    }
    Ok(OverrideVal::Ty(content.parse::<Type>()?))
}

fn parse_patches(content: ParseStream) -> syn::Result<Vec<TypePatch>> {
    let mut out = vec![];
    while !content.is_empty() {
        let name: Ident = content.parse()?;
        let body;
        braced!(body in content);
        let mut p = TypePatch {
            ty: pascal(&name.to_string(), "T"),
            span: name.span(),
            used: false,
            derive: vec![],
            attrs: vec![],
            rename: None,
            serde_manual: false,
            repr: None,
            fields: vec![],
        };
        while !body.is_empty() {
            let key = Ident::parse_any(&body)?;
            match key.to_string().as_str() {
                "field" => {
                    let fspan = key.span();
                    let field = if body.peek(LitStr) {
                        body.parse::<LitStr>()?.value()
                    } else {
                        Ident::parse_any(&body)?.unraw().to_string()
                    };
                    body.parse::<Token![=]>()?;
                    let inner;
                    braced!(inner in body);
                    p.fields.push(FieldPatchEntry {
                        field,
                        patch: parse_field_patch(&inner)?,
                        span: fspan,
                        used: false,
                    });
                }
                other => {
                    body.parse::<Token![=]>()?;
                    match other {
                        "derive" => p.derive = parse_path_list(&body)?,
                        "attrs" => p.attrs = parse_attr_list(&body)?,
                        "name" => p.rename = Some(body.parse::<LitStr>()?.value()),
                        "repr" => p.repr = Some(body.parse()?),
                        "serde" => {
                            let v: Ident = body.parse()?;
                            if v != "manual" {
                                return Err(syn::Error::new(v.span(), "expected `manual`"));
                            }
                            p.serde_manual = true;
                        }
                        _ => {
                            return Err(syn::Error::new(
                                key.span(),
                                format!("unknown patch key `{other}`; expected derive, attrs, name, repr, serde, field"),
                            ))
                        }
                    }
                }
            }
            comma(&body)?;
        }
        out.push(p);
        comma(content)?;
    }
    Ok(out)
}

fn parse_field_patch(inner: ParseStream) -> syn::Result<FieldPatch> {
    let mut f = FieldPatch::default();
    while !inner.is_empty() {
        let key: Ident = inner.parse()?;
        if key == "default" && !inner.peek(Token![=]) {
            // bare `default` => `#[serde(default)]`
            f.default = Some(DefaultPatch::Std);
            comma(inner)?;
            continue;
        }
        inner.parse::<Token![=]>()?;
        match key.to_string().as_str() {
            "name" => f.name = Some(inner.parse::<LitStr>()?.value()),
            "ty" => f.ty = Some(inner.parse()?),
            "skip_serializing_if" => {
                f.skip = Some(if inner.peek(LitBool) {
                    if inner.parse::<LitBool>()?.value {
                        return Err(syn::Error::new(
                            key.span(),
                            "use `skip_serializing_if = false` to remove the skip attribute, or give a path",
                        ));
                    }
                    SkipPatch::Off
                } else {
                    SkipPatch::Path(inner.parse()?)
                })
            }
            "serde_with" => f.with = Some(inner.parse()?),
            "default" => {
                f.default = Some(if inner.peek(LitBool) {
                    inner.parse::<LitBool>()?;
                    DefaultPatch::Std
                } else {
                    DefaultPatch::Path(inner.parse()?)
                })
            }
            "attrs" => f.attrs = parse_attr_list(inner)?,
            other => {
                return Err(syn::Error::new(
                    key.span(),
                    format!("unknown field patch key `{other}`; expected name, ty, skip_serializing_if, serde_with, default, attrs"),
                ))
            }
        }
        comma(inner)?;
    }
    Ok(f)
}

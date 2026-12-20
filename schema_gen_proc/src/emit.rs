//! IR -> Rust tokens.

use crate::generate::Ctx;
use crate::ir::*;
use crate::names::ident;
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote, ToTokens};
use syn::Path;

struct Emitter<'a> {
    ctx: &'a Ctx,
    derive: &'a [Path],
    /// HTTP-method module currently being emitted (`None` = the macro call site's module).
    cur: Option<&'a str>,
}

pub fn emit(ctx: &Ctx, derive: &[Path]) -> TokenStream {
    let mut out = TokenStream::new();
    let top = Emitter { ctx, derive, cur: None };
    for it in ctx.items.iter().filter(|i| i.module.is_none()) {
        out.extend(top.item(it));
    }
    for key in ctx.module_keys() {
        let em = Emitter { ctx, derive, cur: Some(key) };
        let items = ctx.items.iter().filter(|i| i.module.as_deref() == Some(key)).map(|i| em.item(i));
        let name = ident(&ctx.module_name(key));
        let doc = format!("Operations using the HTTP {} method.", key.to_uppercase());
        out.extend(quote! {
            #[doc = #doc]
            pub mod #name {
                #[allow(unused_imports)]
                use super::*;
                #(#items)*
            }
        });
    }
    out.extend(warnings(&ctx.warnings));
    out
}

/// A user-written type is relative to the macro call site; inside a generated module that means
/// one more `super`.
struct Lift;
impl syn::visit_mut::VisitMut for Lift {
    fn visit_path_mut(&mut self, p: &mut Path) {
        if p.leading_colon.is_none() {
            if let Some(first) = p.segments.first_mut() {
                if first.ident == "self" {
                    first.ident = syn::Ident::new("super", first.ident.span());
                } else if first.ident == "super" {
                    let seg: syn::PathSegment = syn::parse_quote!(super);
                    p.segments.insert(0, seg);
                }
            }
        }
        syn::visit_mut::visit_path_mut(self, p);
    }
}

/// Stable Rust has no "warning" diagnostics for proc macros, so use the well-known trick of
/// touching a `#[deprecated(note = ..)]` item, which surfaces the note as a compiler warning.
fn warnings(ws: &[String]) -> TokenStream {
    let items = ws.iter().enumerate().map(|(i, w)| {
        let id = format_ident!("__SCHEMA_GEN_WARNING_{}", i);
        quote! {
            const _: () = {
                #[deprecated(note = #w)]
                const #id: () = ();
                let _ = #id;
            };
        }
    });
    quote!(#(#items)*)
}

fn doc_attr(doc: &Option<String>) -> TokenStream {
    match doc {
        Some(d) if !d.trim().is_empty() => quote!(#[doc = #d]),
        _ => quote!(),
    }
}

fn escape_braces(s: &str) -> String {
    s.replace('{', "{{").replace('}', "}}")
}

/// `/maps/id/{id}/x` => (`"/maps/id/{}/x"`, [`::schema_gen::path_segment(&self.id)`]).
///
/// Placeholders are matched to parameters by their *wire* name and emitted as positional `{}`,
/// so names that aren't valid Rust identifiers (`user-id`, `item.id`) work, and every value is
/// percent-encoded. Any literal braces in the path are escaped.
fn path_format(op: &str, path: &str, fields: &[Field]) -> Result<(String, Vec<TokenStream>), String> {
    let mut template = String::new();
    let mut args = Vec::new();
    let mut rest = path;
    while let Some(open) = rest.find('{') {
        let Some(len) = rest[open + 1..].find('}') else {
            return Err(format!("unclosed `{{` in the path of `{op}`"));
        };
        let name = &rest[open + 1..open + 1 + len];
        let Some(field) = fields.iter().find(|f| f.wire == name) else {
            return Err(format!("path placeholder `{{{name}}}` of `{op}` has no parameter with that name"));
        };
        template.push_str(&escape_braces(&rest[..open]));
        template.push_str("{}");
        let arg = ident(&field.rust);
        args.push(quote!(::schema_gen::path_segment(&self.#arg)));
        rest = &rest[open + len + 2..];
    }
    template.push_str(&escape_braces(rest));
    Ok((template, args))
}

fn last_is(p: &Path, name: &str) -> bool {
    p.segments.last().map_or(false, |s| s.ident == name)
}

impl<'a> Emitter<'a> {
    fn ty(&self, t: &Ty) -> TokenStream {
        match t {
            Ty::Value => quote!(::serde_json::Value),
            Ty::JsonMap => quote!(::serde_json::Map<::std::string::String, ::serde_json::Value>),
            Ty::Prim(s) => syn::parse_str::<syn::Type>(s).expect("valid primitive").into_token_stream(),
            Ty::Named(n) => {
                let i = ident(&self.ctx.final_name(n));
                match (self.cur, self.ctx.module_key_of(n)) {
                    (a, b) if a == b => quote!(#i),
                    (Some(_), None) => quote!(super::#i),
                    (None, Some(m)) => {
                        let m = ident(&self.ctx.module_name(m));
                        quote!(#m::#i)
                    }
                    (Some(_), Some(m)) => {
                        let m = ident(&self.ctx.module_name(m));
                        quote!(super::#m::#i)
                    }
                    (None, None) => quote!(#i),
                }
            }
            Ty::Ext(t) => {
                if self.cur.is_some() {
                    let mut t = t.clone();
                    syn::visit_mut::VisitMut::visit_type_mut(&mut Lift, &mut t);
                    quote!(#t)
                } else {
                    quote!(#t)
                }
            }
            Ty::Option(t) => {
                let t = self.ty(t);
                quote!(::std::option::Option<#t>)
            }
            Ty::Boxed(t) => {
                let t = self.ty(t);
                quote!(::std::boxed::Box<#t>)
            }
            Ty::Vec(t) => {
                let t = self.ty(t);
                quote!(::std::vec::Vec<#t>)
            }
            Ty::Set(t) => {
                let t = self.ty(t);
                let p = self.ctx.set_type.as_ref().expect("set_type configured");
                quote!(#p<#t>)
            }
            Ty::Map(t) => {
                let t = self.ty(t);
                let p = &self.ctx.map_type;
                quote!(#p<::std::string::String, #t>)
            }
            Ty::Tuple(ts) => {
                let ts = ts.iter().map(|t| self.ty(t));
                quote!((#(#ts,)*))
            }
        }
    }

    fn derives(&self, serde: Vec<TokenStream>, unit_only: bool, extra: &[Path]) -> TokenStream {
        let mut seen = std::collections::HashSet::new();
        let mut list: Vec<TokenStream> = vec![];
        let mut push = |ts: TokenStream, list: &mut Vec<TokenStream>| {
            if seen.insert(ts.to_string()) {
                list.push(ts);
            }
        };
        for s in serde {
            push(s, &mut list);
        }
        for p in self.derive.iter().chain(extra) {
            push(quote!(#p), &mut list);
        }
        let has = |n: &str| self.derive.iter().chain(extra).any(|p| last_is(p, n));
        if unit_only && has("Clone") && !has("Copy") {
            push(quote!(Copy), &mut list);
        }
        if list.is_empty() {
            quote!()
        } else {
            quote!(#[derive(#(#list),*)])
        }
    }

    fn field(&self, f: &Field, manual: bool, public: bool) -> TokenStream {
        let name = ident(&f.rust);
        let ty = self.ty(&f.ty);
        let doc = doc_attr(&f.doc);
        let serde = if manual || f.serde.is_empty() {
            quote!()
        } else {
            let s = &f.serde;
            quote!(#[serde(#(#s),*)])
        };
        let attrs = &f.attrs;
        let vis = if public { quote!(pub) } else { quote!() };
        quote!(#doc #serde #(#attrs)* #vis #name: #ty)
    }

    fn default_fns<'b>(&self, fields: impl Iterator<Item = &'b Field>, manual: bool) -> TokenStream {
        if manual {
            return quote!();
        }
        let fns = fields.filter_map(|f| {
            let d = f.default_fn.as_ref()?;
            let name = ident(&d.fn_name);
            let ty = self.ty(&f.ty);
            let json = &d.json;
            Some(quote! {
                #[doc(hidden)]
                #[allow(dead_code)]
                fn #name() -> #ty {
                    ::serde_json::from_str(#json).expect("invalid `default` value in JSON Schema")
                }
            })
        });
        quote!(#(#fns)*)
    }

    fn item(&self, it: &Item) -> TokenStream {
        let patch = self.ctx.patches.iter().find(|p| p.ty == it.base);
        let manual = patch.map_or(false, |p| p.serde_manual);
        let mut extra: Vec<Path> = patch.map(|p| p.derive.clone()).unwrap_or_default();
        if it.op.is_some() {
            extra.extend(self.ctx.request_derive.iter().cloned());
        }
        let attrs: Vec<syn::Attribute> = patch.map(|p| p.attrs.clone()).unwrap_or_default();
        let name = ident(&self.ctx.final_name(&it.base));
        let doc = doc_attr(&it.doc);

        match &it.kind {
            ItemKind::Alias(t) => {
                let t = self.ty(t);
                quote!(#doc pub type #name = #t;)
            }
            ItemKind::Struct { fields, deny_unknown } => {
                let serde = if manual { vec![] } else { vec![quote!(::serde::Serialize), quote!(::serde::Deserialize)] };
                let derive = self.derives(serde, false, &extra);
                let deny = if *deny_unknown && !manual { quote!(#[serde(deny_unknown_fields)]) } else { quote!() };
                let fs = fields.iter().map(|f| self.field(f, manual, true));
                let defaults = self.default_fns(fields.iter(), manual);
                let consts = match &it.op {
                    Some((method, path)) => {
                        let body = match path_format(&format!("{method} {path}"), path, fields) {
                            Ok((_, args)) if args.is_empty() => quote!(::std::string::ToString::to_string(#path)),
                            Ok((template, args)) => {
                                let lit = syn::LitStr::new(&template, Span::call_site());
                                quote!(::std::format!(#lit, #(#args),*))
                            }
                            Err(e) => quote!(::std::compile_error!(#e)),
                        };
                        // `()` when the operation has no documented success body
                        let response = match &it.response {
                            Some(t) => self.ty(t),
                            None => quote!(()),
                        };
                        quote! {
                            impl ::schema_gen::HTTPRequest for #name {
                                /// Success-response type of this operation.
                                type Response = #response;
                                
                                /// HTTP method of this operation.
                                const METHOD: &'static str = #method;
                                /// Path of this operation, relative to the API's `basePath`.
                                const PATH: &'static str = #path;

                                fn format_path(&self) -> ::std::string::String {
                                    #body
                                }
                            }
                        }
                    }
                    None => quote!(),
                };
                quote! {
                    #doc #derive #deny #(#attrs)*
                    pub struct #name { #(#fs),* }
                    #defaults
                    #consts
                }
            }
            ItemKind::Enum { kind, variants } => match kind {
                EnumKind::Str => {
                    let serde = if manual { vec![] } else { vec![quote!(::serde::Serialize), quote!(::serde::Deserialize)] };
                    let derive = self.derives(serde, true, &extra);
                    let vs = variants.iter().map(|v| {
                        let n = ident(&v.name);
                        let doc = doc_attr(&v.doc);
                        let rename = match &v.wire {
                            Some(w) if *w != v.name && !manual => quote!(#[serde(rename = #w)]),
                            _ => quote!(),
                        };
                        quote!(#doc #rename #n)
                    });
                    quote!(#doc #derive #(#attrs)* pub enum #name { #(#vs),* })
                }
                EnumKind::Repr { repr, values } => {
                    let serde = if manual {
                        vec![]
                    } else {
                        vec![quote!(::serde_repr::Serialize_repr), quote!(::serde_repr::Deserialize_repr)]
                    };
                    let derive = self.derives(serde, true, &extra);
                    let repr_id = ident(repr);
                    let vs = variants.iter().zip(values).map(|(v, n)| {
                        let id = ident(&v.name);
                        let doc = doc_attr(&v.doc);
                        let lit = proc_macro2::Literal::i128_unsuffixed(*n);
                        quote!(#doc #id = #lit)
                    });
                    quote!(#doc #derive #[repr(#repr_id)] #(#attrs)* pub enum #name { #(#vs),* })
                }
                EnumKind::Tagged { .. } | EnumKind::Untagged => {
                    let serde = if manual { vec![] } else { vec![quote!(::serde::Serialize), quote!(::serde::Deserialize)] };
                    let derive = self.derives(serde, false, &extra);
                    let tagging = if manual {
                        quote!()
                    } else {
                        match kind {
                            EnumKind::Tagged { tag, content: Option::None } => quote!(#[serde(tag = #tag)]),
                            EnumKind::Tagged { tag, content: Some(c) } => quote!(#[serde(tag = #tag, content = #c)]),
                            _ => quote!(#[serde(untagged)]),
                        }
                    };
                    let tagged = matches!(kind, EnumKind::Tagged { .. });
                    let vs = variants.iter().map(|v| {
                        let n = ident(&v.name);
                        let doc = doc_attr(&v.doc);
                        let rename = match &v.wire {
                            Some(w) if tagged && *w != v.name && !manual => quote!(#[serde(rename = #w)]),
                            _ => quote!(),
                        };
                        let body = match &v.data {
                            VData::Unit => quote!(),
                            VData::Newtype(t) => {
                                let t = self.ty(t);
                                quote!((#t))
                            }
                            VData::Struct(fs) => {
                                let fs = fs.iter().map(|f| self.field(f, manual, false));
                                quote!({ #(#fs),* })
                            }
                        };
                        quote!(#doc #rename #n #body)
                    });
                    let all_fields = variants.iter().flat_map(|v| match &v.data {
                        VData::Struct(fs) => fs.iter().collect::<Vec<_>>(),
                        _ => vec![],
                    });
                    let defaults = self.default_fns(all_fields, manual);
                    quote! {
                        #doc #derive #tagging #(#attrs)*
                        pub enum #name { #(#vs),* }
                        #defaults
                    }
                }
            },
        }
    }
}
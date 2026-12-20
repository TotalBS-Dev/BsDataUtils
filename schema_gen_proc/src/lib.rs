//! `json_schema!` — generate serde types from a JSON Schema at compile time.
//!
//! ```ignore
//! schema_gen::json_schema! {
//!     schema = "schemas/config.json",
//!     overrides { Server = crate::net::Server },
//! }
//! ```
//! See the README for the full option / override / patch reference.

mod emit;
mod generate;
mod input;
mod ir;
mod names;
mod swagger;

use input::{Input, Source};
use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

/// Generate serde types from a JSON Schema document.
#[proc_macro]
pub fn json_schema(ts: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(ts as Input);
    match expand(input, false) {
        Ok(t) => t.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

/// Generate serde types from the `definitions` of a Swagger 2.0 (JSON) document.
/// Accepts the same options as `json_schema!`.
#[proc_macro]
pub fn swagger(ts: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(ts as Input);
    match expand(input, true) {
        Ok(t) => t.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

fn expand(mut input: Input, swagger: bool) -> syn::Result<TokenStream2> {
    let (text, span, track) = match &input.src {
        Source::Inline(l) => (l.value(), l.span(), None),
        Source::File(l) => {
            let dir = std::env::var("CARGO_MANIFEST_DIR")
                .map_err(|_| syn::Error::new(l.span(), "CARGO_MANIFEST_DIR is not set"))?;
            let path = std::path::Path::new(&dir).join(l.value());
            let text = std::fs::read_to_string(&path).map_err(|e| {
                syn::Error::new(l.span(), format!("cannot read schema file {}: {e}", path.display()))
            })?;
            (text, l.span(), Some(path))
        }
    };
    let root: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| syn::Error::new(span, format!("schema is not valid JSON: {e}")))?;

    let mut ops = vec![];
    let (root, pre_warnings) = if swagger {
        let prepared = swagger::prepare(root, &input.overrides, input.paths.unwrap_or(true))
            .map_err(|e| syn::Error::new(span, e))?;
        ops = prepared.ops;
        (prepared.root, prepared.warnings)
    } else {
        if !input.modules.is_empty()
            || input.paths.is_some()
            || !input.request_derive.is_empty()
            || input.serialize_all_params
        {
            return Err(syn::Error::new(
                span,
                "`modules`, `paths`, `request_derive` and `serialize_all_params` are only available in `swagger!`",
            ));
        }
        (root, vec![])
    };

    let derive = input.derive.take().unwrap_or_else(|| {
        vec![syn::parse_quote!(Debug), syn::parse_quote!(Clone), syn::parse_quote!(PartialEq)]
    });

    let mut ctx = generate::Ctx::new(root, span, &mut input);
    ctx.warnings.extend(pre_warnings);
    ctx.ops = ops;
    ctx.run();
    ctx.finish();

    let mut errors = std::mem::take(&mut ctx.errors).into_iter();
    if let Some(mut first) = errors.next() {
        for e in errors {
            first.combine(e);
        }
        return Err(first);
    }

    let mut out = emit::emit(&ctx, &derive);
    if let Ok(dir) = std::env::var("SCHEMA_GEN_DUMP") {
        // Debugging aid: write the generated code (unformatted) to `$SCHEMA_GEN_DUMP/schema_gen_<hash>.rs`.
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut h);
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(format!("{dir}/schema_gen_{:08x}.rs", h.finish() as u32), out.to_string());
    }
    if let Some(p) = track {
        // Makes cargo rebuild when the schema file changes.
        let p = p.to_string_lossy().to_string();
        out.extend(quote!(const _: &str = include_str!(#p);));
    }
    Ok(out)
}

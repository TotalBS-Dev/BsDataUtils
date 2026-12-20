//! Identifier helpers: JSON names -> valid Rust identifiers.

use proc_macro2::Span;
use syn::Ident;

const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "else", "enum", "extern", "false", "fn", "for", "if",
    "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "static",
    "struct", "trait", "true", "type", "unsafe", "use", "where", "while", "async", "await", "dyn",
    "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized",
    "virtual", "yield", "try", "gen",
];

/// Keywords that cannot be written as raw identifiers.
const NO_RAW: &[&str] = &["crate", "self", "Self", "super", "_"];

/// `server_config` / `fooBar` / `foo-bar baz` -> `ServerConfig` / `FooBar` / `FooBarBaz`.
/// Only the first letter of each word is touched, so `HTTPServer` stays as is.
pub fn pascal(s: &str, digit_prefix: &str) -> String {
    let mut out = String::new();
    for word in s.split(|c: char| !c.is_alphanumeric()) {
        // SCREAMING_CASE words become Title case (`VERY_NEGATIVE` -> `VeryNegative`);
        // mixed-case words are left alone (`HTTPServer` stays `HTTPServer`).
        let screaming = word.chars().count() > 1
            && word.chars().next().map_or(false, char::is_alphabetic)
            && !word.chars().any(char::is_lowercase);
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            out.extend(first.to_uppercase());
            if screaming {
                out.push_str(&chars.as_str().to_lowercase());
            } else {
                out.push_str(chars.as_str());
            }
        }
    }
    if out.is_empty() {
        return String::new();
    }
    if out.chars().next().map_or(false, |c| c.is_ascii_digit()) {
        out.insert_str(0, digit_prefix);
    }
    if out == "Self" {
        out.push('_');
    }
    out
}

/// `maxSize` -> `max_size`, `HTTPServer` -> `http_server`, `my-field` -> `my_field`.
pub fn snake(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c.is_alphanumeric() {
            if c.is_uppercase() {
                let prev = i.checked_sub(1).map(|j| chars[j]);
                let next = chars.get(i + 1).copied();
                let boundary = match prev {
                    Some(p) if p.is_lowercase() || p.is_ascii_digit() => true,
                    Some(p) if p.is_uppercase() => next.map_or(false, |n| n.is_lowercase()),
                    _ => false,
                };
                if boundary && !out.is_empty() && !out.ends_with('_') {
                    out.push('_');
                }
                out.extend(c.to_lowercase());
            } else {
                out.push(c);
            }
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        return "field".into();
    }
    if out.chars().next().map_or(false, |c| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

pub fn ident(s: &str) -> Ident {
    if NO_RAW.contains(&s) {
        return Ident::new(&format!("{s}_"), Span::call_site());
    }
    if KEYWORDS.contains(&s) {
        return syn::parse_str::<Ident>(&format!("r#{s}")).expect("valid raw ident");
    }
    Ident::new(s, Span::call_site())
}

/// JSON-pointer escaping of one path segment.
pub fn esc(seg: &str) -> String {
    seg.replace('~', "~0").replace('/', "~1")
}

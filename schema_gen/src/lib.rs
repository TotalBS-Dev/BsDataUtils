use std::borrow::Cow;
use serde::{Serialize};
use serde::de::DeserializeOwned;
pub use schema_gen_proc as proc;
use serde_urlencoded as url_encode;

pub trait HTTPRequest: Serialize {
    type Response: DeserializeOwned;
    const METHOD: &'static str;
    const PATH: &'static str;

    /// formats the url path with arguments from the struct.
    fn format_path(&self) -> String;

    /// Returns the query string (the part after '?')
    fn query_string(&self) -> String {
        url_encode::to_string(self).unwrap()
    }
}

/// Renders a path parameter for use inside a URL path segment: serialized with serde (so enums
/// use their wire name), then percent-encoded. Only unreserved characters (`A-Z a-z 0-9 - . _ ~`)
/// are left as they are, so `/`, `?`, `#`, `%`, spaces and non-ASCII text can't change the shape
/// of the URL.
pub fn path_segment<T: serde::Serialize + ?Sized>(value: &T) -> String {
    let raw = match serde_json::to_value(value).expect("path parameters must be serializable") {
        serde_json::Value::String(s) => s,
        other => other.to_string(), // numbers, bools
    };
    percent_encode(&raw)
}

fn percent_encode(s: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => out.push(b as char),
            _ => {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 15) as usize] as char);
            }
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RequestEndpoint {
    pub endpoint: Cow<'static, str>,
}

impl RequestEndpoint {
    /// If you add a trailing '/', it will be removed.
    pub fn new(endpoint_url: impl Into<Cow<'static, str>>) -> Self {
        let mut endpoint = endpoint_url.into();
        if endpoint.ends_with('/') {
            match &mut endpoint {
                Cow::Owned(s) => *s = s.strip_suffix("/").unwrap().to_string(),
                Cow::Borrowed(s) => *s = s.strip_suffix("/").unwrap(),
            }
        }
        Self { endpoint }
    }

    pub fn format_request(&self, request: &impl HTTPRequest) -> String {
        format!("{}{}", self.endpoint, request.format_path())
    }
    
    pub fn get_endpoint(&self) -> &str {
        &self.endpoint
    }
}

pub mod prelude {
    pub use schema_gen_proc::*;
    pub use super::{HTTPRequest, RequestEndpoint};
}
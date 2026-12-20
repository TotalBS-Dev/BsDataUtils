#![allow(dead_code)]
use schema_gen::prelude::*;
use serde_json::json;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ts(pub String);

mod beatsaver {
    use super::*;

    swagger! {
        schema = "tests/schemas/beatsaver.json",
        overrides { Float = f32, Short = i16, format "date-time" = super::Ts },
    }

    #[test]
    fn paths_are_formatted_and_encoded() {
        assert_eq!(get::MapsId { id: "abc".into() }.format_path(), "/maps/id/abc");
        // reserved / unsafe characters can't change the shape of the URL
        assert_eq!(
            get::MapsId { id: "a b/c?d#e%f\u{e9}".into() }.format_path(),
            "/maps/id/a%20b%2Fc%3Fd%23e%25f%C3%A9"
        );
        assert_eq!(get::MapsUploader { id: 7, page: -2 }.format_path(), "/maps/uploader/7/-2");
        // no placeholders
        assert_eq!(get::Vote { since: None }.format_path(), "/vote");
        assert_eq!(<get::Vote as HTTPRequest>::METHOD, "GET");
        assert_eq!(<post::PlaylistsIdBatch as HTTPRequest>::PATH, "/playlists/id/{id}/batch");
    }

    fn response_is<R: HTTPRequest<Response = T>, T>() {}

    #[test]
    fn response_types() {
        response_is::<get::MapsId, MapDetail>();                 // $ref => the definition
        response_is::<get::Vote, Vec<VoteSummary>>();            // alias of an array definition
        response_is::<post::Vote, ActionResponse>();
        response_is::<post::PlaylistsIdBatch, ActionResponse>(); // first 2xx with a schema (404/400 ignored)
        response_is::<get::MapsLatest, SearchResponse>();
    }

    #[test]
    fn endpoint_joins() {
        let ep = RequestEndpoint::new("https://api.beatsaver.com/");
        assert_eq!(ep.format_request(&get::MapsId { id: "x y".into() }), "https://api.beatsaver.com/maps/id/x%20y");
    }
}

// parameter names that are not valid Rust identifiers must not break the macro
mod odd_names {
    use super::*;

    swagger! {
        schema_str = r##"{ "swagger": "2.0", "definitions": {}, "paths": {
          "/users/{user-id}/items/{item.id}/{kind}": { "get": { "parameters": [
            { "name": "user-id", "in": "path", "type": "string" },
            { "name": "item.id", "in": "path", "type": "integer", "format": "int32" },
            { "name": "kind", "in": "path", "type": "string", "enum": ["a b", "c/d"] },
            { "name": "X-Api-Key", "in": "header", "type": "string" },
            { "name": "my-param", "in": "query", "type": "string" } ] } },
          "/a/{x}/{x}": { "get": { "parameters": [ { "name": "x", "in": "path", "type": "integer", "format": "int32" } ] } } } }"##,
    }

    #[test]
    fn odd_names() {
        let r = get::UsersItems {
            user_id: "\u{fc}/ x".into(),
            item_id: 5,
            kind: get::UsersItemsKind::AB,
            x_api_key: Some("secret".into()),
            my_param: None,
        };
        // enum values use their wire name, then get encoded
        assert_eq!(r.format_path(), "/users/%C3%BC%2F%20x/items/5/a%20b");
        let r = get::UsersItems { kind: get::UsersItemsKind::CD, ..r };
        assert!(r.format_path().ends_with("/c%2Fd"));
        // a placeholder used twice
        assert_eq!(get::A { x: 3 }.format_path(), "/a/3/3");
        // only query params are serialized (header / path ones are skipped)
        assert_eq!(serde_json::to_value(&r).unwrap(), json!({}));
    }
}

mod responses {
    use super::*;

    swagger! {
        schema_str = r##"{ "swagger": "2.0", "definitions": { "Thing": { "type": "object", "properties": { "n": { "type": "integer" } } } },
          "paths": {
            "/inline": { "get": { "responses": { "200": { "description": "ok", "schema": { "type": "object", "properties": { "ok": { "type": "boolean" } } } } } } },
            "/none":   { "delete": { "responses": { "204": { "description": "gone" } } } },
            "/list":   { "get": { "responses": { "200": { "description": "ok", "schema": { "type": "array", "items": { "$ref": "#/definitions/Thing" } } } } } },
            "/other":  { "get": { "responses": { "200": { "description": "ok", "schema": { "$ref": "#/definitions/Thing" } } } } } } }"##,
    }

    fn response_is<R: HTTPRequest<Response = T>, T>() {}

    #[test]
    fn response_kinds() {
        response_is::<get::Inline, get::InlineResponse>(); // inline schema => its own type
        response_is::<delete::None, ()>();                  // no schema => ()
        response_is::<get::List, Vec<Thing>>();
        response_is::<get::Other, Thing>();
    }
}
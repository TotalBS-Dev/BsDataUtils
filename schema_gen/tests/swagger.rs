#![allow(dead_code)]
use schema_gen::prelude::*;
use serde_json::json;

/// Stand-in for e.g. `chrono::DateTime<Utc>`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ts(pub String);

mod beatsaver {
    use super::*;

    swagger! {
        schema = "tests/schemas/beatsaver.json",
        overrides {
            // Java boxed numbers come out as empty objects in Swagger
            Float = f32,
            Short = i16,
            format "date-time" = super::Ts,
        },
        patch {
            // the same 2-value enum is used in two places and was named after its first use
            AccountStandingEntryType { name = "Suspension" },
        },
    }

    fn sample() -> serde_json::Value {
        json!({
            "id": "1a2b",
            "name": "Some map",
            "uploaded": "2024-01-02T03:04:05Z",
            "declaredAi": "None",
            "tags": ["tech", "k-pop", ""],
            "uploader": { "id": 7, "name": "me", "type": "DISCORD", "suspensions": ["Upload"],
                          "stats": { "avgBpm": 120.5, "totalMaps": 3 } },
            "metadata": { "bpm": 128.0, "duration": 200 },
            "stats": { "score": 0.5, "sentiment": "MOSTLY_POSITIVE", "upvotes": 10 },
            "versions": [{
                "hash": "abc", "state": "Published", "sageScore": 2,
                "diffs": [{ "characteristic": "90Degree", "difficulty": "ExpertPlus",
                            "environment": "KDAEnvironment", "nps": 7.5, "stars": 5.5,
                            "paritySummary": { "errors": 0 } }]
            }]
        })
    }

    #[test]
    fn deserializes_and_round_trips() {
        let m: MapDetail = serde_json::from_value(sample()).unwrap();
        assert_eq!(serde_json::to_value(&m).unwrap(), sample());
    }

    #[test]
    fn types() {
        let m: MapDetail = serde_json::from_value(sample()).unwrap();
        // no `required` anywhere in this API, so every field is optional
        let _: Option<String> = m.id.clone();
        let _: Option<Ts> = m.uploaded.clone();
        assert_eq!(m.declaredAi_is_none(), false);
        let up: UserDetail = m.uploader.clone().unwrap();
        let _: Option<i32> = up.id;
        // `type` is a keyword => raw identifier, wire name unchanged
        assert_eq!(up.r#type, Some(UserDetailType::Discord));
        // `Float` override
        let _: Option<f32> = up.stats.clone().unwrap().avg_bpm;
        // `Short` override
        let v = &m.versions.as_ref().unwrap()[0];
        assert_eq!(v.sage_score, Some(2i16));
        // enum values that aren't identifiers
        let d = &v.diffs.as_ref().unwrap()[0];
        assert_eq!(d.characteristic, Some(MapDifficultyCharacteristic::V90Degree));
        assert_eq!(d.difficulty, Some(MapDifficultyDifficulty::ExpertPlus));
        let tags = m.tags.clone().unwrap();
        assert_eq!(tags, vec![MapDetailTagsItem::Tech, MapDetailTagsItem::KPop, MapDetailTagsItem::Empty]);
        assert_eq!(serde_json::to_value(MapDetailTagsItem::KPop).unwrap(), json!("k-pop"));
        // identical inline enums are generated once (renamed by the patch)
        let _: Option<Vec<Suspension>> = up.suspensions.clone();
        // plain array definition
        let _: ListOfVoteSummary = vec![VoteSummary::default_for_test()];
        // empty-object definition => JSON map
        let _: IPlaylistConfig = Default::default();
        // `None` is a legal variant name
        assert_eq!(m.declared_ai, Some(MapDetailDeclaredAi::None));
    }

    // ---- operations ---------------------------------------------------------------------

    #[test]
    fn operations_are_grouped_by_method_module() {
        // `get::Vote` / `post::Vote` for the same path
        let g = get::Vote { since: Some(Ts("2024-01-01T00:00:00Z".into())) };
        let p = post::Vote { body: VoteRequest { auth: None, direction: Some(true), hash: Some("h".into()) } };
        assert_eq!((get::Vote::METHOD, get::Vote::PATH), ("GET", "/vote"));
        assert_eq!((post::Vote::METHOD, post::Vote::PATH), ("POST", "/vote"));
        // success responses: alias to a definition, named after the operation
        let _: get::VoteResponse = Vec::new();
        let _: post::VoteResponse = ActionResponse::default_for_test();
        // 404 / 400 responses are not generated; the first 2xx with a schema is used
        let _: post::PlaylistsIdBatchResponse = ActionResponse::default_for_test();
        let _ = (g, p);
    }

    #[test]
    fn request_fields() {
        // path params are always required (the doc says `required: false`); query params are Option
        let u = get::MapsUploader { id: 7, page: 2 };
        let _: (i32, i64) = (u.id, u.page);
        let l = get::MapsLatest {
            after: None,
            automapper: Some(true),
            before: None,
            page_size: Some(50),
            sort: Some(get::MapsLatestSort::Updated),
        };
        // defaults are documented, not baked in (and the string "0"/"20" defaults don't break anything)
        // `Serialize` writes only query parameters => usable directly as a query string
        assert_eq!(serde_json::to_value(&l).unwrap(), json!({ "automapper": true, "pageSize": 50, "sort": "UPDATED" }));
        assert_eq!(serde_json::to_value(&u).unwrap(), json!({}));
        // body parameters are a plain `body` field whatever the spec calls them
        let b = post::PlaylistsIdBatch {
            id: 1,
            body: PlaylistBatchRequest { hashes: None, ignore_unknown: None, in_playlist: Some(true), keys: None },
        };
        assert_eq!(serde_json::to_value(&b).unwrap(), json!({}));
        assert_eq!(post::PlaylistsIdBatch::PATH, "/playlists/id/{id}/batch");
    }

    #[test]
    fn query_overrides_and_shared_inline_enums() {
        let s = get::SearchText {
            max_bpm: Some(120.0f32), // `schema: {$ref: Float}` + the Float override
            order: Some(get::SearchTextOrder::Relevance),
            leaderboard: None,
            page: 0,
            q: "x".into(), // required query param => plain String
            tags: None
        };
        // the identical `order` enum in `/search/v1` is the same type, not a copy
        let v = get::SearchV1 { order: s.order.clone(), page: 1, q: "y".into() };
        assert_eq!(serde_json::to_value(&v).unwrap(), json!({ "order": "Relevance", "q": "y" }));
    }

    impl MapDetail {
        fn declaredAi_is_none(&self) -> bool {
            self.declared_ai.is_none()
        }
    }
    impl ActionResponse {
        fn default_for_test() -> Self {
            serde_json::from_value(json!({})).unwrap()
        }
    }
    type Vs = Vec<VoteSummary>;
    trait NewList {
        fn new() -> Self;
    }
    impl NewList for Vs {
        fn new() -> Self {
            Vec::new()
        }
    }
    impl VoteSummary {
        fn default_for_test() -> Self {
            serde_json::from_value(json!({})).unwrap()
        }
    }
}

// ---- two invocations in one module: rename the second one's modules ----------------------------
mod twice {
    use super::*;

    swagger! {
        schema_str = r##"{ "swagger": "2.0",
          "paths": { "/ping": { "get": { "responses": { "200": { "description": "ok", "schema": { "$ref": "#/definitions/Pong" } } } } } },
          "definitions": { "Pong": { "type": "object", "properties": { "at": { "type": "string", "format": "date-time" } } } } }"##,
        overrides { format "date-time" = super::Ts },
    }

    swagger! {
        schema_str = r##"{ "swagger": "2.0",
          "paths": { "/ping": {
              "parameters": [ { "name": "verbose", "in": "query", "type": "boolean" } ],
              "get":  { "operationId": "checkHealth", "responses": { "200": { "description": "ok", "schema": { "type": "object", "properties": { "ok": { "type": "boolean" } } } } } },
              "post": { "parameters": [ { "name": "b", "in": "body", "schema": { "$ref": "#/definitions/Health" } } ],
                        "responses": { "200": { "description": "ok", "schema": { "$ref": "#/definitions/Health" } } } } } },
          "definitions": { "Health": { "type": "object", "properties": { "ok": { "type": "boolean" } } } } }"##,
        modules { get = get2, post = post2 },
        request_derive = [Default],
    }

    #[test]
    fn module_renames() {
        // first invocation keeps `get`
        let _: get::PingResponse = Pong { at: Some(Ts("t".into())) };
        // second one uses get2 / post2; `operationId` names the operation; path-level params are merged
        let r = get2::CheckHealth { verbose: Some(true) };
        assert_eq!(get2::CheckHealth::PATH, "/ping");
        // inline response schema becomes its own type, `CheckHealthResponse`
        let resp: get2::CheckHealthResponse = serde_json::from_value(json!({ "ok": true })).unwrap();
        assert_eq!(resp.ok, Some(true));
        // `request_derive = [Default]`
        let _ = get2::CheckHealth::default();
        let _ = post2::Ping { verbose: None, body: Some(Health { ok: Some(false) }) };
        let _: post2::PingResponse = Health { ok: None };
        let _ = r;
    }
}

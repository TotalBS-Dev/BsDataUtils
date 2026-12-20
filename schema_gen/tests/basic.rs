#![allow(dead_code)]
use schema_gen::prelude::*;
use serde_json::json;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MyUuid(pub String);

mod basic {
    use super::*;

    json_schema! {
        schema = "tests/schemas/config.json",
        overrides { format "uuid" = MyUuid },
    }

    fn sample() -> serde_json::Value {
        json!({
            "name": "demo",
            "primary": { "host": "a.example", "port": 80 },
            "backup": { "host": "b.example", "port": 81 },
            "mirrors": [{ "host": "c.example", "port": 82 }],
            "level": 10,
            "mode": "slow-and-steady",
            "retries": 3,
            "labels": { "env": "prod" },
            "shape": { "type": "circle", "data": { "radius": 1.5 } },
            "event": { "kind": "key", "key": "q", "shift": true },
            "id": { "ns": "x", "id": 7 },
            "tree": { "value": 1, "left": { "value": 2 }, "children": [{ "value": 3 }] },
            "request_id": "123e4567-e89b-12d3-a456-426614174000",
            "maxItems": 5,
            "limits": { "cpu": 2.0 },
            "backup_limits": { "cpu": 4.0, "mem": 8 }
        })
    }

    #[test]
    fn round_trips() {
        let cfg: Config = serde_json::from_value(sample()).unwrap();
        assert_eq!(serde_json::to_value(&cfg).unwrap(), sample());
    }

    #[test]
    fn types_are_what_we_expect() {
        let cfg: Config = serde_json::from_value(sample()).unwrap();
        // reuse by name: `Server` everywhere
        let _: Server = cfg.primary.clone();
        let _: Option<Server> = cfg.backup.clone();
        let _: Vec<Server> = cfg.mirrors.clone().unwrap();
        // repr enum
        assert_eq!(cfg.level, Level::Error);
        assert_eq!(Level::Error as u8, 10);
        // string enum with renamed variant
        assert_eq!(cfg.mode, Some(ConfigMode::SlowAndSteady));
        // adjacent tagging
        assert_eq!(cfg.shape, Some(Shape::Circle(Circle { radius: 1.5 })));
        // internal tagging with struct variants
        assert_eq!(
            cfg.event,
            Some(Event::Key { key: "q".into(), shift: Some(true) })
        );
        // untagged
        assert_eq!(cfg.id, Some(Id::Pair(Pair { ns: "x".into(), id: 7 })));
        // format override
        assert_eq!(cfg.request_id, Some(MyUuid("123e4567-e89b-12d3-a456-426614174000".into())));
        // recursion is boxed automatically
        let tree = cfg.tree.unwrap();
        let _: Option<Box<Node>> = tree.left;
        let _: Option<Vec<Node>> = tree.children;
        // identical inline structs are generated once
        let _: Option<ConfigLimits> = cfg.limits;
        let _: Option<ConfigLimits> = cfg.backup_limits;
        // property names are snake_cased, wire names preserved
        assert_eq!(cfg.max_items, Some(5));
    }

    #[test]
    fn optional_fields_are_skipped_and_defaults_apply() {
        let cfg: Config = serde_json::from_value(json!({
            "name": "n", "primary": { "host": "h", "port": 1 }, "level": 0
        }))
        .unwrap();
        assert_eq!(cfg.retries, 3); // schema default, field is `u64`, not Option
        let out = serde_json::to_value(&cfg).unwrap();
        assert_eq!(out, json!({ "name": "n", "primary": { "host": "h", "port": 1 }, "level": 0, "retries": 3 }));
    }

    #[test]
    fn unit_variants_and_deny_unknown_fields() {
        let s: Shape = serde_json::from_value(json!({ "type": "empty" })).unwrap();
        assert_eq!(s, Shape::Empty);
        assert_eq!(serde_json::to_value(&Event::Quit).unwrap(), json!({ "kind": "quit" }));
        // `additionalProperties: false` => deny_unknown_fields
        assert!(serde_json::from_value::<Server>(json!({ "host": "h", "port": 1, "extra": true })).is_err());
    }

    #[test]
    fn untagged_order() {
        assert_eq!(serde_json::from_value::<Id>(json!(5)).unwrap(), Id::Integer(5));
        assert_eq!(serde_json::from_value::<Id>(json!("x")).unwrap(), Id::String("x".into()));
    }
}

// ---------------------------------------------------------------------------------------------
// overrides + patches
// ---------------------------------------------------------------------------------------------

pub mod hand {
    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
    pub struct Server {
        pub host: String,
        pub port: u16,
        pub tls: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
    #[serde(rename_all = "lowercase")]
    pub enum Mode {
        #[default]
        Fast,
        Slow,
    }

    pub fn is_zero_opt(n: &Option<u8>) -> bool {
        *n == Some(0)
    }

    pub fn is_zero(n: &u8) -> bool {
        *n == 0
    }
}

mod overrides {
    use super::*;

    json_schema! {
        schema = "tests/schemas/config.json",
        derive = [Debug, Clone, PartialEq],
        overrides {
            // level 1: replace a whole type (not generated, every $ref uses this path)
            Server = crate::hand::Server,
            // level 2: replace ONE field's whole type
            Config.mode = crate::hand::Mode,
            // whole-type override => the user writes `Option<T>` themselves
            Config.retries = Option<u8>,
            Config.limits = Option<serde_json::Value>,
            "#/properties/request_id" = String,
        },
        patch {
            Config {
                field retries = { skip_serializing_if = crate::hand::is_zero_opt },
                field mode = { default },
                field name = { name = "title" },
            },
            Level { name = "LogLevel" },
            Circle { derive = [Default] },
        },
    }

    #[test]
    fn overrides_apply() {
        // `Server` is NOT generated here: the hand-written one is used
        let cfg: Config = serde_json::from_value(json!({
            "name": "n",
            "primary": { "host": "h", "port": 1, "tls": true },
            "level": 2
        }))
        .unwrap();
        let _: crate::hand::Server = cfg.primary;
        assert_eq!(cfg.mode, crate::hand::Mode::Fast); // `default` from the patch
        assert_eq!(cfg.retries, None);
        assert_eq!(cfg.title, "n"); // field renamed by patch, wire name unchanged
        let _: LogLevel = cfg.level; // type renamed by patch
        let _: Option<serde_json::Value> = cfg.limits;
        let _: Circle = Circle::default();
    }

    #[test]
    fn custom_skip_replaces_default_skip() {
        let mk = |retries| Config {
            title: "n".into(),
            primary: crate::hand::Server { host: "h".into(), port: 1, tls: false },
            backup: None,
            mirrors: None,
            level: LogLevel::Debug,
            mode: crate::hand::Mode::Slow,
            retries,
            labels: None,
            shape: None,
            event: None,
            id: None,
            tree: None,
            request_id: None,
            max_items: None,
            limits: None,
            backup_limits: None,
        };
        // Some(0) is skipped by the user's `is_zero_opt`; None is NOT skipped (no automatic
        // `Option::is_none` once the user supplies their own skip function)
        assert!(serde_json::to_value(mk(Some(0))).unwrap().get("retries").is_none());
        assert_eq!(serde_json::to_value(mk(None)).unwrap()["retries"], json!(null));
        assert_eq!(serde_json::to_value(mk(Some(4))).unwrap()["retries"], json!(4));
    }
}

#![allow(dead_code)]
use schema_gen::prelude::*;
use serde_json::json;
use std::collections::BTreeSet;

// ---- assorted schema constructs, from an inline string ----------------------------------------
mod constructs {
    use super::*;

    json_schema! {
        schema_str = r##"{
          "title": "Doc",
          "type": "object",
          "required": ["pair", "tuple"],
          "properties": {
            "pair": { "allOf": [
                { "$ref": "#/$defs/Base" },
                { "type": "object", "required": ["extra"], "properties": { "extra": { "type": "string" } } }
            ]},
            "tuple": { "type": "array", "prefixItems": [{ "type": "string" }, { "type": "integer" }], "items": false },
            "tags": { "type": "array", "uniqueItems": true, "items": { "type": "string" } },
            "flex": { "type": ["string", "integer"] },
            "maybe": { "type": ["string", "null"] },
            "prio": { "oneOf": [
                { "const": 1, "title": "Low", "description": "Low priority" },
                { "const": 2, "title": "High" }
            ]},
            "color": { "oneOf": [{ "const": "red", "title": "Red" }, { "const": "green" }] },
            "free": {},
            "obj": { "type": "object" },
            "ref_desc": { "$ref": "#/$defs/Base", "description": "described reference" }
          },
          "$defs": {
            "Base": { "type": "object", "required": ["id"], "properties": { "id": { "type": "integer", "format": "int32" } } },
            "Unused": { "type": "string" }
          }
        }"##,
        set_type = std::collections::BTreeSet,
        derive = [Debug, Clone, PartialEq],
    }

    #[test]
    fn constructs_work() {
        let doc: Doc = serde_json::from_value(json!({
            "pair": { "id": 1, "extra": "x" },
            "tuple": ["a", 2],
            "tags": ["b", "a", "b"],
            "flex": 3,
            "maybe": null,
            "prio": 2,
            "color": "green",
            "obj": { "k": 1 },
            "ref_desc": { "id": 9 }
        }))
        .unwrap();
        // allOf merged into one struct (id: i32 from the `int32` format)
        let _: i32 = doc.pair.id;
        assert_eq!(doc.pair.extra, "x");
        // tuple
        let _: (String, i64) = doc.tuple.clone();
        // uniqueItems + set_type
        let tags: BTreeSet<String> = doc.tags.clone().unwrap();
        assert_eq!(tags.len(), 2);
        // type: [string, integer] => untagged enum
        assert_eq!(doc.flex, Some(DocFlex::Integer(3)));
        // nullable + optional collapses to a single Option
        let _: Option<String> = doc.maybe.clone();
        // oneOf of consts => repr enum named from `title`
        assert_eq!(doc.prio, Some(DocPrio::High));
        assert_eq!(DocPrio::Low as u8, 1);
        assert_eq!(doc.color, Some(DocColor::Green));
        assert_eq!(serde_json::to_value(DocColor::Red).unwrap(), json!("red"));
        let _: Option<serde_json::Value> = doc.free.clone();
        let _: Option<serde_json::Map<String, serde_json::Value>> = doc.obj.clone();
        let _: Option<Base> = doc.ref_desc.clone();
        // unreferenced $defs are still generated
        let _: Unused = String::new();
    }
}

// ---- hints, variant overrides, manual serde ---------------------------------------------------
pub mod hand {
    #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
    pub struct ClickPayload {
        pub x: i64,
        pub y: i64,
    }
}

mod hints {
    use super::*;

    json_schema! {
        schema_str = r##"{
          "$defs": {
            "Pet": { "oneOf": [{ "$ref": "#/$defs/Cat" }, { "$ref": "#/$defs/Dog" }] },
            "Cat": { "type": "object", "required": ["lives"], "properties": { "lives": { "type": "integer" } } },
            "Dog": { "type": "object", "required": ["good"], "properties": { "good": { "type": "boolean" } } },
            "Anon": { "oneOf": [
                { "type": "object", "required": ["a"], "properties": { "a": { "type": "integer" } } },
                { "type": "object", "required": ["b"], "properties": { "b": { "type": "string" } } }
            ]},
            "Click": { "oneOf": [
                { "type": "object", "required": ["kind", "x", "y"],
                  "properties": { "kind": { "const": "click" }, "x": { "type": "integer" }, "y": { "type": "integer" } } },
                { "type": "object", "required": ["kind"], "properties": { "kind": { "const": "quit" } } }
            ]}
        }
        }"##,
        overrides {
            // no discriminator in the schema: force internal tagging
            Pet = internal(tag = "type"),
            Click.variant("click") = crate::hand::ClickPayload,
        },
        explain = ["Pet", "Anon", "Click"],
    }

    #[test]
    fn forced_internal_tagging() {
        let p: Pet = serde_json::from_value(json!({ "type": "Cat", "lives": 9 })).unwrap();
        assert_eq!(p, Pet::Cat { lives: 9 });
        assert_eq!(serde_json::to_value(Pet::Dog { good: true }).unwrap(), json!({ "type": "Dog", "good": true }));
    }

    #[test]
    fn objects_without_discriminator_are_untagged() {
        assert_eq!(serde_json::from_value::<Anon>(json!({ "b": "x" })).unwrap(), Anon::Object2(AnonObject2 { b: "x".into() }));
    }

    #[test]
    fn variant_override() {
        let c: Click = serde_json::from_value(json!({ "kind": "click", "x": 1, "y": 2 })).unwrap();
        assert_eq!(c, Click::Click(crate::hand::ClickPayload { x: 1, y: 2 }));
        assert_eq!(serde_json::from_value::<Click>(json!({ "kind": "quit" })).unwrap(), Click::Quit);
    }
}

mod manual {
    use super::*;

    json_schema! {
        schema = "tests/schemas/config.json",
        patch { Circle { serde = manual }, Server { derive = [Hash, Eq] } },
    }

    // Hand-written serde impls for the generated `Circle`.
    impl serde::Serialize for Circle {
        fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            use serde::ser::SerializeMap;
            let mut m = s.serialize_map(Some(1))?;
            m.serialize_entry("r", &self.radius)?;
            m.end()
        }
    }
    impl<'de> serde::Deserialize<'de> for Circle {
        fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            #[derive(serde::Deserialize)]
            struct Raw {
                r: f64,
            }
            Raw::deserialize(d).map(|r| Circle { radius: r.r })
        }
    }

    #[test]
    fn manual_serde_is_used_inside_generated_types() {
        let s: Shape = serde_json::from_value(json!({ "type": "circle", "data": { "r": 2.0 } })).unwrap();
        assert_eq!(s, Shape::Circle(Circle { radius: 2.0 }));
        assert_eq!(serde_json::to_value(&s).unwrap(), json!({ "type": "circle", "data": { "r": 2.0 } }));
        let _ = std::collections::HashSet::<Server>::new();
    }
}

// ---- lenient fallback -------------------------------------------------------------------------
mod lenient {
    use super::*;

    json_schema! {
        schema_str = r##"{
          "$defs": {
            "Payment": {
              "type": "object",
              "properties": { "method": { "enum": ["card", "wire"] }, "card_number": { "type": "string" } },
              "if": { "properties": { "method": { "const": "card" } } },
              "then": { "required": ["card_number"] }
            },
            "Event": { "oneOf": [
                { "type": "object", "properties": { "kind": { "const": "click" } } },
                { "type": "object", "properties": { "type": { "const": "key" } } }
            ]},
            "Fine": { "type": "string" }
          }
        }"##,
        lenient = ["Payment", "Event"],
    }

    #[test]
    fn falls_back_to_value() {
        let _: Payment = json!({ "anything": true });
        let _: Event = json!("whatever");
        let _: Fine = String::new();
    }
}

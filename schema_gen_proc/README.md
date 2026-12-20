# schema_gen

Yes it's vibe-coded, but I CANNOT be bothered to manually write structs
to match a schema when said schema could change slightly
at a random time and ruin my entire day.

`json_schema!` generates serde types from a JSON Schema at compile time.

Your crate needs: `serde` (with `derive`), `serde_json`, and `serde_repr` (only if the schema has integer enums).

```rust
schema_gen::json_schema! {
    schema = "schemas/config.json",        // relative to CARGO_MANIFEST_DIR; or schema_str = r#"..."#

    derive = [Debug, Clone, PartialEq],    // default; added on top of Serialize/Deserialize
    root = "Config",                       // root type name when the schema has no `title`
    deny_unknown_fields = true,            // omit to follow `additionalProperties: false`
    lenient = ["Payment"],                 // or `true`: unrepresentable => serde_json::Value
    map_type = std::collections::BTreeMap, // default HashMap
    set_type = std::collections::BTreeSet, // `uniqueItems` arrays use it (default: Vec)
    explain = ["Shape"],                   // print how an enum was interpreted (as a warning)

    overrides {
        Server = crate::net::Server,                 // skip generating; every $ref uses this
        Config.mode = crate::modes::Mode,            // replace ONE field's whole type
        Config.retries = Option<u8>,                 // optional field => write Option<..> yourself
        Event.variant("click") = crate::ClickData,   // replace ONE variant's payload
        "#/properties/timeout" = std::time::Duration,// by JSON pointer
        format "uuid" = uuid::Uuid,                  // every {"type":"string","format":"uuid"}
        Shape = adjacent(tag = "type", content = "data"), // force a tagging style
        // also: Shape = internal(tag = "kind"),  Shape = untagged,  Config.x = raw
    },

    patch {
        Server {
            derive = [Hash],
            attrs = [#[serde(rename_all = "camelCase")]],
            name = "ServerConfig",       // rename the Rust type
            serde = manual,              // keep the type, you write Serialize/Deserialize
            repr = u16,                  // integer enums
            field host = { name = "hostname" },
            field port = { ty = u16 },   // same as `Server.port = u16`
            field timeout = {
                skip_serializing_if = crate::util::is_zero, // replaces the automatic Option::is_none
                // skip_serializing_if = false,             // removes it
                serde_with = crate::util::duration_secs,    // #[serde(with = "...")]
                default,                                    // or `default = path::to::fn`
                attrs = [#[allow(dead_code)]],
            },
        },
    },
}
```

## Mapping

| Schema                                                          | Rust                                                                              |
|-----------------------------------------------------------------|-----------------------------------------------------------------------------------|
| object + properties                                             | `struct`; non-required => `Option<T>` + `skip_serializing_if = "Option::is_none"` |
| non-required with `default`                                     | `T` + `#[serde(default = "..")]` (generated helper)                               |
| `additionalProperties: {..}` only                               | `HashMap<String, T>`; with properties => `#[serde(flatten)]` map field            |
| `additionalProperties: false`                                   | `#[serde(deny_unknown_fields)]`                                                   |
| array / `prefixItems`                                           | `Vec<T>` (or `set_type`) / tuple                                                  |
| string `enum`                                                   | unit enum with `#[serde(rename)]`                                                 |
| integer `enum` (`x-enum-varnames`)                              | `#[repr(u8/i16/..)]` enum via `serde_repr`                                        |
| `oneOf` of `const`s (+`title`)                                  | string / repr enum                                                                |
| `oneOf`/`anyOf` objects sharing a const string key              | internally tagged; struct variants, tag field removed                             |
| ... same, but only `{tag, content\|data\|payload\|value\|body}` | adjacently tagged                                                                 |
| `oneOf`/`anyOf` with no discriminator                           | `#[serde(untagged)]`, schema order (emits a warning for objects)                  |
| `type: [T, "null"]`, `nullable`, `oneOf [.., null]`             | `Option<T>`                                                                       |
| `allOf`                                                         | merged into one struct (conflicts => unrepresentable)                             |
| repeated identical inline subschemas                            | one generated type, reused by name                                                |
| self-referencing types                                          | `Box` inserted automatically                                                      |

Unrepresentable (`if/then/else`, `not`, `patternProperties`, `dependentSchemas`, mixed-type enums,
inconsistent tag keys, tagged objects mixed with non-objects, conflicting `allOf`) are compile errors
with suggested fixes unless `lenient`.

Overrides and patches that match nothing are compile errors (catches typos / stale entries).

Debugging: `SCHEMA_GEN_DUMP=/tmp/out cargo build` writes the generated code to `/tmp/out`.

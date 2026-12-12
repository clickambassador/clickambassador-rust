//! Every response and request-body type against an example built from its schema (tests/fixtures/examples.json,
//! written by scripts/generate.py), with every property and with only the required ones: it must parse, and writing
//! it back must give the same JSON.

use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

#[rustfmt::skip]
mod generated;

fn check<T: DeserializeOwned + Serialize>(what: &str, id: &str, example: &Value) {
    let parsed: T = serde_json::from_value(example.clone()).unwrap_or_else(|e| panic!("{what} of {id}: {e}"));
    let written = serde_json::to_value(&parsed).unwrap();
    assert_eq!(&written, example, "{what} of {id} does not round-trip");
}

#[test]
fn every_schema_round_trips() {
    let all: Value = serde_json::from_str(include_str!("../fixtures/examples.json")).unwrap();
    for variant in ["full", "minimal"] {
        generated::check_all(&all[variant]["responses"], &all[variant]["bodies"]);
    }
}

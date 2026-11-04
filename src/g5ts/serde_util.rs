//! Lenient serde helpers. The firmware sends the same field as `"1"`, `1` or
//! `true` depending on the daemon.

use serde::de::{self, Deserializer};
use serde::{Deserialize, Serializer};
use serde_json::Value;

fn value_to_string(v: Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(if b { "1" } else { "0" }.to_string()),
        other => Some(other.to_string()),
    }
}

fn value_to_i64(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(*b as i64),
        _ => None,
    }
}

fn value_to_bool(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => n.as_i64().map(|n| n != 0),
        Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "on" | "yes" | "enable" | "enabled" => Some(true),
            "0" | "false" | "off" | "no" | "disable" | "disabled" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// `Option<String>` from a string, number or bool.
pub fn opt_string<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(Option::<Value>::deserialize(d)?.and_then(value_to_string))
}

/// `Option<i64>` from a number or numeric string. Empty or non-numeric strings become `None`.
pub fn opt_i64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
    Ok(Option::<Value>::deserialize(d)?
        .as_ref()
        .and_then(value_to_i64))
}

/// `Option<u64>` from a number or numeric string.
pub fn opt_u64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    Ok(Option::<Value>::deserialize(d)?
        .as_ref()
        .and_then(value_to_i64)
        .and_then(|n| u64::try_from(n).ok()))
}

/// `Option<bool>` from `"1"/"0"`, `1/0`, `true/false`, `"on"/"off"`.
pub fn opt_bool<'de, D: Deserializer<'de>>(d: D) -> Result<Option<bool>, D::Error> {
    Ok(Option::<Value>::deserialize(d)?
        .as_ref()
        .and_then(value_to_bool))
}

/// `Vec<T>` that also accepts `null`, `""` or a missing field as empty.
pub fn lenient_vec<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    match Option::<Value>::deserialize(d)? {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::String(s)) if s.is_empty() => Ok(Vec::new()),
        Some(v @ Value::Array(_)) => serde_json::from_value(v).map_err(de::Error::custom),
        Some(other) => Err(de::Error::custom(format!("expected array, got {other}"))),
    }
}

pub fn bool_str01<S: Serializer>(b: &bool, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(if *b { "1" } else { "0" })
}

pub fn bool_int01<S: Serializer>(b: &bool, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_i32(if *b { 1 } else { 0 })
}

pub fn opt_bool_str01<S: Serializer>(b: &Option<bool>, s: S) -> Result<S::Ok, S::Error> {
    match b {
        Some(b) => bool_str01(b, s),
        None => s.serialize_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use serde_json::json;

    #[derive(Deserialize)]
    struct T {
        #[serde(default, deserialize_with = "opt_string")]
        s: Option<String>,
        #[serde(default, deserialize_with = "opt_i64")]
        i: Option<i64>,
        #[serde(default, deserialize_with = "opt_bool")]
        b: Option<bool>,
        #[serde(default, deserialize_with = "lenient_vec")]
        v: Vec<i64>,
    }

    #[test]
    fn lenient_values() {
        let t: T = serde_json::from_value(json!({"s": 5, "i": "42", "b": "1", "v": ""})).unwrap();
        assert_eq!(t.s.as_deref(), Some("5"));
        assert_eq!(t.i, Some(42));
        assert_eq!(t.b, Some(true));
        assert!(t.v.is_empty());

        let t: T = serde_json::from_value(json!({"i": "", "b": 0, "v": [1, 2]})).unwrap();
        assert_eq!(t.s, None);
        assert_eq!(t.i, None);
        assert_eq!(t.b, Some(false));
        assert_eq!(t.v, vec![1, 2]);
    }
}

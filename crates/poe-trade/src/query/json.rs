//! JSON helpers reproducing JavaScript's behaviour (`dot-prop`'s `setProperty`, `JSON.stringify`).

use serde_json::{Map, Value};

/// A number as `JSON.stringify` writes it: integers without fraction, `NaN` as `null`.
#[must_use]
pub fn num(n: f64) -> Value {
    const MAX_EXACT: f64 = 9_007_199_254_740_992.0;
    if n.fract() == 0.0 && n.abs() < MAX_EXACT {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "checked to be an exact integer"
        )]
        return Value::from(n as i64);
    }
    serde_json::Number::from_f64(n).map_or(Value::Null, Value::Number)
}

/// `setProperty(object, path, value)`: creates the intermediate objects even when `value` is
/// `undefined` (`None`), which then leaves the last key out.
pub fn set_property(object: &mut Map<String, Value>, path: &str, value: Option<Value>) {
    let mut parts = path.split('.').peekable();
    let mut current = object;
    while let Some(key) = parts.next() {
        if parts.peek().is_none() {
            match value {
                Some(v) => {
                    current.insert(key.to_owned(), v);
                }
                None => {
                    current.remove(key);
                }
            }
            return;
        }
        let entry = current
            .entry(key.to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        let Value::Object(next) = entry else {
            unreachable!("just made an object")
        };
        current = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_like_javascript() {
        assert_eq!(num(1.0).to_string(), "1");
        assert_eq!(num(-0.0).to_string(), "0");
        assert_eq!(num(0.5).to_string(), "0.5");
        assert_eq!(num(f64::NAN), Value::Null);
    }

    #[test]
    fn creates_parents_for_undefined() {
        let mut m = Map::new();
        set_property(&mut m, "a.b.min", None);
        set_property(&mut m, "a.c", Some(num(2.0)));
        assert_eq!(Value::Object(m).to_string(), r#"{"a":{"b":{},"c":2}}"#);
    }
}

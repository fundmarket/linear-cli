//! Deserializers for fields Linear's schema types as `Float` but that only ever
//! hold whole numbers, such as issue priority, issue estimate and cycle number.
//!
//! They accept a JSON integer or a float with no fractional part, and reject a
//! real fraction rather than truncating it.

use serde::Deserialize;
use serde::Deserializer;
use serde::de::Error;
use serde::de::Unexpected;

pub fn deserialize<'de, D>(deserializer: D) -> Result<i32, D::Error>
where
    D: Deserializer<'de>,
{
    to_i32(f64::deserialize(deserializer)?)
}

pub fn deserialize_option<'de, D>(deserializer: D) -> Result<Option<i32>, D::Error>
where
    D: Deserializer<'de>,
{
    Option::<f64>::deserialize(deserializer)?
        .map(to_i32)
        .transpose()
}

fn to_i32<E: Error>(value: f64) -> Result<i32, E> {
    let in_range = (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&value);
    if in_range && value.fract() == 0.0 {
        #[allow(clippy::cast_possible_truncation)]
        Ok(value as i32)
    } else {
        Err(E::invalid_value(
            Unexpected::Float(value),
            &"a whole number in the i32 range",
        ))
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;
    use serde_json::json;

    #[derive(Debug, Deserialize)]
    struct Required {
        #[serde(deserialize_with = "super::deserialize")]
        value: i32,
    }

    #[derive(Debug, Deserialize)]
    struct Optional {
        #[serde(default, deserialize_with = "super::deserialize_option")]
        value: Option<i32>,
    }

    fn required(value: serde_json::Value) -> Result<i32, serde_json::Error> {
        serde_json::from_value::<Required>(json!({ "value": value })).map(|r| r.value)
    }

    fn optional(value: serde_json::Value) -> Result<Option<i32>, serde_json::Error> {
        serde_json::from_value::<Optional>(json!({ "value": value })).map(|o| o.value)
    }

    #[test]
    fn accepts_an_integer() {
        assert_eq!(required(json!(2)).unwrap(), 2);
        assert_eq!(required(json!(-3)).unwrap(), -3);
        assert_eq!(optional(json!(5)).unwrap(), Some(5));
    }

    #[test]
    fn accepts_a_float_without_a_fraction() {
        assert_eq!(required(json!(2.0)).unwrap(), 2);
        assert_eq!(optional(json!(0.0)).unwrap(), Some(0));
    }

    #[test]
    fn rejects_a_float_with_a_fraction() {
        let error = required(json!(2.5)).unwrap_err();
        assert_eq!(
            error.to_string(),
            "invalid value: floating point `2.5`, expected a whole number in the i32 range"
        );
        assert!(optional(json!(0.5)).is_err());
    }

    #[test]
    fn rejects_a_number_outside_the_i32_range() {
        assert!(required(json!(1e10)).is_err());
    }

    #[test]
    fn option_accepts_null_and_a_missing_field() {
        assert_eq!(optional(json!(null)).unwrap(), None);
        assert_eq!(
            serde_json::from_value::<Optional>(json!({})).unwrap().value,
            None
        );
    }

    #[test]
    fn serializes_as_a_plain_integer() {
        assert_eq!(serde_json::to_string(&2_i32).unwrap(), "2");
    }
}

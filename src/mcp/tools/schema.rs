//! The JSON Schema subset advertised for each tool, and its argument check.
use super::*;

pub(super) fn duration() -> Value {
    json!({"type":"integer","minimum":0,"maximum":5000,"default":200,
        "description":"Hold in milliseconds, then release automatically. 0 releases now."})
}

pub(super) fn numeric(kind: Kind, min: f64, max: f64) -> Value {
    json!({"type":if kind == Kind::Int {"integer"} else {"number"}, "minimum":min, "maximum":max})
}

pub(super) fn object(mut properties: Value) -> Value {
    let required: Vec<_> = properties
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, spec)| spec.get("default").is_none())
        .map(|(k, _)| k)
        .collect();
    let mut schema = json!({"type":"object","required":required,"additionalProperties":false});
    // A null default marks an optional argument with no value on omission.
    // Never advertise null as the default for a non-nullable array.
    for spec in properties.as_object_mut().unwrap().values_mut() {
        if spec.get("default") == Some(&Value::Null) {
            spec.as_object_mut().unwrap().remove("default");
        }
    }
    schema["properties"] = properties;
    schema
}

// Only the constructs used in our generated schemas. Timeline cue arguments
// are checked against the resolved leaf tool before a plan can be armed.
pub(super) fn validate(field: &Value, value: &Value, path: &str) -> Res<()> {
    let valid = match field["type"].as_str() {
        Some("object") => {
            let values = value
                .as_object()
                .ok_or_else(|| format!("Expected object at {path}"))?;
            if let Some(required) = field["required"].as_array() {
                for key in required {
                    let key = key.as_str().unwrap();
                    if !values.contains_key(key) {
                        return Err(format!("Missing {path}.{key}"));
                    }
                }
            }
            if field["additionalProperties"] == false {
                for (key, v) in values {
                    validate(&field["properties"][key], v, &format!("{path}.{key}"))?;
                }
            }
            true
        }
        Some("array") => {
            let arr = value
                .as_array()
                .ok_or_else(|| format!("Expected array at {path}"))?;
            if !(field["minItems"].as_u64().unwrap()..=field["maxItems"].as_u64().unwrap())
                .contains(&(arr.len() as u64))
            {
                return Err(format!("Invalid length at {path}"));
            }
            for (i, v) in arr.iter().enumerate() {
                validate(&field["items"], v, &format!("{path}[{i}]"))?;
            }
            true
        }
        Some("number" | "integer") => value.as_f64().is_some_and(|v| {
            (field["type"] != "integer" || value.is_i64())
                && (v as f32).is_finite()
                && field["minimum"].as_f64().is_none_or(|min| v >= min)
                && field["maximum"].as_f64().is_none_or(|max| v <= max)
        }),
        Some("boolean") => value.is_boolean(),
        Some("string") => value.as_str().is_some_and(|s| {
            let len = s.chars().count() as u64;
            len <= field["maxLength"].as_u64().unwrap()
                && len >= field["minLength"].as_u64().unwrap_or(0)
                && field["enum"]
                    .as_array()
                    .is_none_or(|allowed| allowed.contains(value))
        }),
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(format!("Invalid or unexpected argument {path}"))
    }
}

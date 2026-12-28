use dfir_log_core::{EventDetail, EventRow, QueryPage};
use serde::Serialize;
use serde_json::{Number, Value};

const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

#[derive(Serialize)]
#[serde(untagged)]
pub(crate) enum EventReply<T> {
    Native(T),
    Exact(Value),
}

fn unsafe_integer(number: &Number) -> bool {
    number
        .as_i64()
        .is_some_and(|n| n.unsigned_abs() > MAX_SAFE_INTEGER)
        || number.as_u64().is_some_and(|n| n > MAX_SAFE_INTEGER)
}

fn needs_exact_value(value: &Value) -> bool {
    match value {
        Value::Number(number) => unsafe_integer(number),
        Value::Array(values) => values.iter().any(needs_exact_value),
        Value::Object(fields) => fields.values().any(needs_exact_value),
        _ => false,
    }
}

fn needs_exact_event(row: &EventRow) -> bool {
    row.fields
        .response_bytes
        .is_some_and(|n| n.unsigned_abs() > MAX_SAFE_INTEGER)
        || row
            .fields
            .json_fields
            .as_ref()
            .is_some_and(|fields| fields.values().any(needs_exact_value))
}

fn preserve_integers(value: &mut Value) {
    match value {
        Value::Number(number) if unsafe_integer(number) => {
            *value = Value::String(number.to_string())
        }
        Value::Array(values) => values.iter_mut().for_each(preserve_integers),
        Value::Object(fields) => fields.values_mut().for_each(preserve_integers),
        _ => {}
    }
}

fn preserve_event(row: &mut Value) {
    // Keep storage and the versioned export schema numeric. Only the webview
    // representation needs a decimal string for numbers it cannot retain.
    for key in ["responseBytes", "jsonFields"] {
        if let Some(value) = row.get_mut(key) {
            preserve_integers(value);
        }
    }
}

pub(crate) fn detail(detail: EventDetail) -> Result<EventReply<EventDetail>, String> {
    if !needs_exact_event(&detail.event) {
        return Ok(EventReply::Native(detail));
    }
    let mut value = serde_json::to_value(detail).map_err(|error| error.to_string())?;
    preserve_event(&mut value);
    Ok(EventReply::Exact(value))
}

pub(crate) fn page(page: QueryPage) -> Result<EventReply<QueryPage>, String> {
    if !page.rows.iter().any(needs_exact_event) {
        return Ok(EventReply::Native(page));
    }
    let mut value = serde_json::to_value(page).map_err(|error| error.to_string())?;
    if let Some(rows) = value.get_mut("rows").and_then(Value::as_array_mut) {
        rows.iter_mut().for_each(preserve_event);
    }
    Ok(EventReply::Exact(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use dfir_log_core::{Engine, FieldFilter, ParserMode, Query, SearchField};
    use std::{io::Write, sync::atomic::AtomicBool};

    #[test]
    fn desktop_replies_preserve_exact_integers_without_changing_normal_numbers() {
        let mut engine = Engine::new().unwrap();
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("evidence.jsonl");
        std::fs::File::create(&path)
            .unwrap()
            .write_all(
                concat!(
                    "{\"responseBytes\":9007199254740993,\"nested\":[18446744073709551615,17]}\n",
                    "{\"responseBytes\":9007199254740991}\n",
                )
                .as_bytes(),
            )
            .unwrap();
        engine
            .import(
                &path,
                ParserMode::JsonLines,
                &AtomicBool::new(false),
                |_| {},
            )
            .unwrap();
        let stored = engine.detail(1).unwrap();
        assert_eq!(
            stored.event.fields.response_bytes,
            Some(9_007_199_254_740_993)
        );
        let details = serde_json::to_value(detail(stored).unwrap()).unwrap();
        assert_eq!(details["responseBytes"], "9007199254740993");
        assert_eq!(details["jsonFields"]["nested"][0], "18446744073709551615");
        assert_eq!(details["jsonFields"]["nested"][1], 17);
        let list = engine
            .query(&Query {
                limit: 2,
                ..Default::default()
            })
            .unwrap();
        let rows = serde_json::to_value(page(list).unwrap()).unwrap();
        assert_eq!(rows["rows"][0]["responseBytes"], "9007199254740993");
        assert_eq!(rows["rows"][1]["responseBytes"], 9_007_199_254_740_991_u64);
        let filtered = engine
            .query(&Query {
                limit: 2,
                field_filter: Some(FieldFilter {
                    field: SearchField::ResponseBytes,
                    value: details["responseBytes"].as_str().unwrap().into(),
                }),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(filtered.total, 1);
        assert_eq!(filtered.rows[0].id, 1);
    }
}

use crate::{EngineError, ParseStatus, ParsedFields, MAX_LINE_BYTES};
use chrono::DateTime;
use evtx::{
    EvtxParser, ParserSettings, SerializedEvtxRecord, EVTX_CHUNK_SIZE, EVTX_FILE_HEADER_SIZE,
};
use serde_json::{json, Map, Value};
use std::io::{Read, Seek};

pub(crate) const SIGNATURE: &[u8] = b"ElfFile\0";
const EVENT_NS: &str = "http://schemas.microsoft.com/win/2004/08/events/event";

fn child<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    name: &str,
) -> Option<roxmltree::Node<'a, 'input>> {
    node.children()
        .find(|child| child.has_tag_name((EVENT_NS, name)))
}

pub(crate) fn reader<T: Read + Seek>(input: T, len: u64) -> Result<EvtxParser<T>, EngineError> {
    let payload = len
        .checked_sub(EVTX_FILE_HEADER_SIZE as u64)
        .filter(|payload| payload.is_multiple_of(EVTX_CHUNK_SIZE as u64))
        .ok_or(EngineError::InvalidEvtx)?;
    let parser = EvtxParser::from_read_seek(input).map_err(|_| EngineError::InvalidEvtx)?;
    let header = parser.header();
    if !header.validate_checksum()
        || usize::from(header.header_block_size) != EVTX_FILE_HEADER_SIZE
        || u64::from(header.chunk_count) > payload / EVTX_CHUNK_SIZE as u64
    {
        return Err(EngineError::InvalidEvtx);
    }
    Ok(parser.with_configuration(ParserSettings::new().validate_checksums(true).indent(false)))
}

pub(crate) fn event_fields(
    record: &SerializedEvtxRecord<String>,
) -> Result<ParsedFields, EngineError> {
    if record.data.len() > MAX_LINE_BYTES {
        return Err(EngineError::EvtxRecordTooLarge);
    }
    let document =
        roxmltree::Document::parse(&record.data).map_err(|_| EngineError::InvalidEvtx)?;
    let event = document.root_element();
    if !event.has_tag_name((EVENT_NS, "Event")) {
        return Err(EngineError::InvalidEvtx);
    }
    let system = child(event, "System");
    let field = |name| system.and_then(|system| child(system, name));
    let mut attributes = Map::new();
    // The binary record ID is distinct from the event type and can exceed JS integer precision.
    attributes.insert(
        "evtx.recordId".into(),
        json!(record.event_record_id.to_string()),
    );
    for (key, value) in [
        (
            "evtx.provider",
            field("Provider").and_then(|node| node.attribute("Name")),
        ),
        (
            "evtx.channel",
            field("Channel").and_then(|node| node.text()),
        ),
        (
            "evtx.computer",
            field("Computer").and_then(|node| node.text()),
        ),
    ] {
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            attributes.insert(key.into(), Value::String(value.into()));
        }
    }
    if let Some(event_id) = field("EventID")
        .and_then(|node| node.text())
        .and_then(|text| text.parse::<u16>().ok())
    {
        attributes.insert("evtx.eventId".into(), json!(event_id));
    }
    let timestamp = field("TimeCreated").and_then(|node| node.attribute("SystemTime"));
    let timestamp_ms = timestamp
        .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
        .map(|value| value.timestamp_millis());
    let parse_error = match (timestamp, timestamp_ms) {
        (None, _) => Some("EVTX event has no TimeCreated SystemTime.".into()),
        (Some(_), None) => Some("Invalid EVTX TimeCreated SystemTime.".into()),
        _ => None,
    };
    Ok(ParsedFields {
        parser: "evtx".into(),
        timestamp: timestamp.map(str::to_owned),
        timestamp_ms,
        parse_status: if parse_error.is_some() {
            ParseStatus::Partial
        } else {
            ParseStatus::Parsed
        },
        parse_error,
        json_fields: Some(attributes),
        ..Default::default()
    })
}

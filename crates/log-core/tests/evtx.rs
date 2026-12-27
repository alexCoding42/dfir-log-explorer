use dfir_log_core::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    sync::atomic::{AtomicBool, Ordering},
};

const EVENT_NS: &str = "http://schemas.microsoft.com/win/2004/08/events/event";
const FIRST_ID: u64 = 9_007_199_254_740_993;

#[cfg(windows)]
#[test]
#[ignore = "requires an EVTX file and Windows Event Log reference from the test script"]
fn windows_export_matches_windows_event_log() {
    let path = std::path::PathBuf::from(std::env::var_os("DFIR_EVTX_ORACLE_FILE").unwrap());
    let reference: Vec<Value> = serde_json::from_slice(
        &fs::read(std::env::var_os("DFIR_EVTX_ORACLE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(reference.len(), 2);
    let mut engine = Engine::new().unwrap();
    let summary = engine
        .import(&path, ParserMode::Auto, &AtomicBool::new(false), |_| {})
        .unwrap();
    assert_eq!(summary.total_events, reference.len() as u64);
    let page = engine
        .query(&Query {
            limit: 10,
            ..Default::default()
        })
        .unwrap();
    let mut record_ids = std::collections::BTreeSet::new();
    let mut event_ids = std::collections::BTreeSet::new();
    for row in page.rows {
        let detail = engine.detail(row.id).unwrap();
        let fields = detail.event.fields.json_fields.unwrap();
        let record_id = fields["evtx.recordId"]
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap();
        assert!(record_ids.insert(record_id), "Duplicate binary record ID");
        let event_id = fields["evtx.eventId"].as_u64().unwrap();
        assert!(event_ids.insert(event_id), "Duplicate synthetic event ID");
        let expected = reference
            .iter()
            .find(|event| event["eventId"] == event_id)
            .unwrap_or_else(|| panic!("Unexpected synthetic event ID {event_id}"));
        for (attribute, oracle) in [
            ("evtx.eventId", "eventId"),
            ("evtx.provider", "provider"),
            ("evtx.channel", "channel"),
            ("evtx.computer", "computer"),
        ] {
            assert_eq!(fields[attribute], expected[oracle]);
        }
        assert_eq!(
            detail.event.fields.timestamp_ms,
            expected["timestampMs"].as_i64()
        );
        let xml = detail.decoded_xml.unwrap();
        let document = roxmltree::Document::parse(&xml).unwrap();
        let xml_record_id = document
            .root_element()
            .children()
            .find(|node| node.has_tag_name((EVENT_NS, "System")))
            .and_then(|system| {
                system
                    .children()
                    .find(|node| node.has_tag_name((EVENT_NS, "EventRecordID")))
            })
            .and_then(|node| node.text())
            .unwrap_or_default();
        // The export's physical record ID and the original XML record ID can differ.
        assert_eq!(expected["xmlRecordId"], xml_record_id);
        assert!(xml.contains(&format!("DFIR Log Explorer synthetic EVTX {event_id}")));
    }
}

fn crc(bytes: &[u8]) -> u32 {
    let mut crc = flate2::Crc::new();
    crc.update(bytes);
    crc.sum()
}

fn name(buf: &mut Vec<u8>, value: &str) {
    let offset = buf.len() as u32 + 4;
    let units: Vec<_> = value.encode_utf16().collect();
    let hash = units.iter().fold(0u32, |hash, unit| {
        hash.wrapping_mul(65599).wrapping_add(u32::from(*unit))
    }) as u16;
    buf.extend(offset.to_le_bytes());
    buf.extend(0u32.to_le_bytes());
    buf.extend(hash.to_le_bytes());
    buf.extend((units.len() as u16).to_le_bytes());
    buf.extend(units.into_iter().flat_map(u16::to_le_bytes));
    buf.extend([0, 0]);
}

fn value(buf: &mut Vec<u8>, value: &str) {
    let units: Vec<_> = value.encode_utf16().collect();
    buf.extend([5, 1]); // Value token, UTF-16 string
    buf.extend((units.len() as u16).to_le_bytes());
    buf.extend(units.into_iter().flat_map(u16::to_le_bytes));
}

fn element(
    buf: &mut Vec<u8>,
    tag: &str,
    attribute: Option<(&str, &str)>,
    children: impl FnOnce(&mut Vec<u8>),
) {
    buf.push(if attribute.is_some() { 0x41 } else { 1 });
    let size_at = buf.len();
    buf.extend([0; 4]);
    name(buf, tag);
    if let Some((key, attr_value)) = attribute {
        let attr_size_at = buf.len();
        buf.extend([0; 4]);
        buf.push(6);
        name(buf, key);
        value(buf, attr_value);
        let attr_size = (buf.len() - attr_size_at - 4) as u32;
        buf[attr_size_at..attr_size_at + 4].copy_from_slice(&attr_size.to_le_bytes());
    }
    buf.push(2);
    children(buf);
    buf.push(4);
    let size = (buf.len() - size_at - 4) as u32;
    buf[size_at..size_at + 4].copy_from_slice(&size.to_le_bytes());
}

// Two invented events in one EVTX chunk. Every name and payload is synthetic.
fn fixture(computer: &str, broken_second_record: bool) -> Vec<u8> {
    let mut chunk = vec![0; 512];
    let mut last_record = 0;
    for (record_id, provider, event_id) in [
        (FIRST_ID, "DFIR Explorer Test", "101"),
        (FIRST_ID + 1, "DFIR Explorer Test", "102"),
    ] {
        last_record = chunk.len();
        chunk.extend([0x2a, 0x2a, 0, 0]);
        chunk.extend([0; 4]);
        chunk.extend(record_id.to_le_bytes());
        chunk.extend(133_485_408_000_000_000u64.to_le_bytes());
        chunk.extend([0x0f, 1, 1, 0]);
        if broken_second_record && record_id > FIRST_ID {
            chunk.push(0xfe);
        } else {
            element(&mut chunk, "Event", Some(("xmlns", EVENT_NS)), |buf| {
                element(buf, "System", None, |buf| {
                    element(buf, "Provider", Some(("Name", provider)), |_| {});
                    element(buf, "EventID", None, |buf| value(buf, event_id));
                    element(
                        buf,
                        "TimeCreated",
                        Some(("SystemTime", "2024-01-01T00:00:00.0000000Z")),
                        |_| {},
                    );
                    element(buf, "EventRecordID", None, |buf| {
                        value(buf, &record_id.to_string())
                    });
                    element(buf, "Channel", None, |buf| value(buf, "Application"));
                    element(buf, "Computer", None, |buf| value(buf, computer));
                });
            });
        }
        chunk.push(0);
        chunk.resize((chunk.len() + 4).next_multiple_of(8) - 4, 0);
        let size = (chunk.len() - last_record + 4) as u32;
        chunk[last_record + 4..last_record + 8].copy_from_slice(&size.to_le_bytes());
        chunk.extend(size.to_le_bytes());
    }
    chunk[..8].copy_from_slice(b"ElfChnk\0");
    chunk[8..16].copy_from_slice(&1u64.to_le_bytes());
    chunk[16..24].copy_from_slice(&2u64.to_le_bytes());
    chunk[24..32].copy_from_slice(&FIRST_ID.to_le_bytes());
    chunk[32..40].copy_from_slice(&(FIRST_ID + 1).to_le_bytes());
    let end = chunk.len() as u32;
    let events_crc = crc(&chunk[512..]);
    for (offset, value) in [
        (40, 128),
        (44, last_record as u32),
        (48, end),
        (52, events_crc),
    ] {
        chunk[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    let chunk_crc = crc(&[&chunk[..120], &chunk[128..512]].concat());
    chunk[124..128].copy_from_slice(&chunk_crc.to_le_bytes());
    chunk.resize(65536, 0);
    let mut header = vec![0; 4096];
    header[..8].copy_from_slice(b"ElfFile\0");
    header[24..32].copy_from_slice(&(FIRST_ID + 2).to_le_bytes());
    header[32..36].copy_from_slice(&128u32.to_le_bytes());
    for (offset, value) in [(36, 1u16), (38, 3), (40, 4096), (42, 1)] {
        header[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }
    let header_crc = crc(&header[..120]);
    header[124..128].copy_from_slice(&header_crc.to_le_bytes());
    header.extend(chunk);
    header
}

#[test]
fn import_filter_reopen_and_export_evtx_provenance() {
    let temp = tempfile::tempdir().unwrap();
    let first = temp.path().join("first.evtx");
    let second = temp.path().join("other.bin");
    let input = fixture("workstation-test-1", false);
    fs::write(&first, &input).unwrap();
    fs::write(&second, fixture("workstation-test-2", false)).unwrap();
    let cancelled = AtomicBool::new(false);
    let mut engine = Engine::new().unwrap();
    let summary = engine
        .import(&first, ParserMode::Auto, &cancelled, |_| {})
        .unwrap();
    let other = engine
        .import(&second, ParserMode::Auto, &cancelled, |_| {})
        .unwrap();
    assert_eq!(summary.parser_mode, ParserMode::Evtx);
    assert_eq!(summary.total_events, 2);
    assert_eq!(summary.total_lines, 0);
    assert_eq!(summary.sha256, format!("{:x}", Sha256::digest(&input)));
    assert_ne!(summary.sha256, other.sha256);
    let query = Query {
        parser: Some(ParserMode::Evtx),
        field_filters: vec![
            FieldFilter {
                field: SearchField::EvtxProvider,
                value: "DFIR Explorer Test".into(),
            },
            FieldFilter {
                field: SearchField::EvtxEventId,
                value: "101".into(),
            },
        ],
        limit: 10,
        ..Default::default()
    };
    let page = engine.query(&query).unwrap();
    assert_eq!(page.total, 2);
    assert_ne!(page.rows[0].source_id, page.rows[1].source_id);
    for row in &page.rows {
        let preview = row.fields.json_fields.as_ref().unwrap();
        assert_eq!(preview.len(), 1);
        assert_eq!(preview["evtx.recordId"], FIRST_ID.to_string());
        let fields = engine
            .detail(row.id)
            .unwrap()
            .event
            .fields
            .json_fields
            .unwrap();
        assert_eq!(fields["evtx.eventId"], 101);
        assert_eq!(fields["evtx.channel"], "Application");
        assert_eq!(row.fields.timestamp_ms, Some(1_704_067_200_000));
    }
    let provider_search = Query {
        search: "explorer".into(),
        search_field: SearchField::EvtxProvider,
        limit: 10,
        ..Default::default()
    };
    assert_eq!(engine.query(&provider_search).unwrap().total, 4);
    let id = page.rows[0].id;
    let xml = engine.detail(id).unwrap().decoded_xml.unwrap();
    assert!(xml.contains("workstation-test-1"));

    let saved = temp.path().join("investigation.dfir");
    engine.save_case(&saved).unwrap();
    drop(engine);
    fs::remove_file(first).unwrap();
    let engine = Engine::open_case(&saved).unwrap();
    assert_eq!(
        engine.detail(id).unwrap().decoded_xml.as_deref(),
        Some(xml.as_str())
    );
    assert_eq!(
        engine.case_summary().unwrap().sources[0].sha256,
        summary.sha256
    );

    for include_raw in [false, true] {
        let output = temp.path().join(format!("case-{include_raw}.jsonl"));
        assert_eq!(
            engine
                .export(
                    &query,
                    ExportFormat::JsonLines,
                    include_raw,
                    &output,
                    &cancelled,
                    |_| {}
                )
                .unwrap(),
            2
        );
        let exported = fs::read_to_string(output).unwrap();
        let item: Value = serde_json::from_str(exported.lines().next().unwrap()).unwrap();
        assert_eq!(item["source"]["sha256"], summary.sha256);
        assert_eq!(
            item["event"]["jsonFields"]["evtx.recordId"],
            FIRST_ID.to_string()
        );
        assert!(item["event"].get("raw").is_none());
        assert!(item["event"].get("lineNumber").is_none());
        assert_eq!(
            item["event"].get("decodedXml"),
            include_raw.then(|| json!(xml)).as_ref()
        );
    }
    let csv = temp.path().join("case.csv");
    assert_eq!(
        engine
            .export(&query, ExportFormat::Csv, true, &csv, &cancelled, |_| {})
            .unwrap(),
        2
    );
    assert!(fs::read_to_string(csv).unwrap().contains("decodedXml"));
}

#[test]
fn bad_evtx_and_cancellation_leave_no_partial_source() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("sample.evtx");
    let good = fixture("workstation-test", false);
    let flag = AtomicBool::new(false);
    let mut engine = Engine::new().unwrap();
    fs::write(&path, &good).unwrap();
    engine
        .import(&path, ParserMode::Evtx, &flag, |_| {})
        .unwrap();
    for invalid in [
        &good[..good.len() - 1],
        &fixture("workstation-test", true),
        b"ElfFile\0",
        b"not EVTX",
    ] {
        fs::write(&path, invalid).unwrap();
        assert!(matches!(
            engine.import(&path, ParserMode::Auto, &flag, |_| {}),
            Err(EngineError::InvalidEvtx)
        ));
        assert_eq!(engine.case_summary().unwrap().sources.len(), 1);
        assert_eq!(
            engine
                .query(&Query {
                    limit: 10,
                    ..Default::default()
                })
                .unwrap()
                .total,
            2
        );
    }
    fs::write(&path, &good).unwrap();
    assert!(matches!(
        engine.import(&path, ParserMode::Evtx, &flag, |_| flag
            .store(true, Ordering::Relaxed)),
        Err(EngineError::Cancelled)
    ));
    assert_eq!(engine.case_summary().unwrap().sources.len(), 1);
}

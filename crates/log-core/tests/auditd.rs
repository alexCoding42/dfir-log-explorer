use dfir_log_core::*;
use flate2::{write::GzEncoder, Compression};
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    sync::atomic::{AtomicBool, Ordering},
};
use tempfile::{tempdir, NamedTempFile};

fn file(bytes: &[u8]) -> NamedTempFile {
    let mut file = NamedTempFile::new().unwrap();
    file.write_all(bytes).unwrap();
    file
}

const LINES: [&[u8]; 8] = [
    b"node=lab-a type=SYSCALL msg=audit(1760000000.123400:7): success=yes\r\n",
    b"node=lab-b type=USER_LOGIN msg=audit(1760000000.1234:7): res=success\n",
    b"node=lab-a type=PATH msg=audit(1760000000.1234:7): name=\"/tmp/needle\"\n",
    b"node=lab-a type=SYSCALL msg=audit(1760000000.1235:7): success=yes\n",
    b"malformed line\n",
    b"node=lab-a type=EOE msg=audit(1760000000.1234:7): \n",
    b"type=USER_START msg=audit(1760000000.1234:7): res=success\n",
    b"node=lab-a type=PROCTITLE msg=audit(1760000000.1234:7): broken=\xff",
];

#[test]
fn groups_interleaved_records_and_retains_each_source_position_after_reopen() {
    let input = file(&LINES.concat());
    let dir = tempdir().unwrap();
    let case = dir.path().join("audit.dfir");
    let flag = AtomicBool::new(false);
    let mut engine = Engine::new().unwrap();
    let summary = engine
        .import(input.path(), ParserMode::Auto, &flag, |_| {})
        .unwrap();
    assert_eq!(summary.parser_mode, ParserMode::Auditd);
    assert_eq!((summary.total_lines, summary.total_events), (8, 5));
    assert_eq!((summary.parsed_events, summary.unparsed_events), (4, 1));
    assert_eq!(
        summary.sha256,
        format!("{:x}", Sha256::digest(LINES.concat()))
    );
    assert_eq!(summary.warning_events, 2);
    engine.save_case(&case).unwrap();
    drop(input);
    drop(engine);
    let mut engine = Engine::open_case(&case).unwrap();
    let query = Query {
        parser: Some(ParserMode::Auditd),
        search: "needle".into(),
        limit: PAGE_SIZE,
        ..Default::default()
    };
    let page = engine.query(&query).unwrap();
    assert_eq!(page.total, 1);
    let detail = engine.detail(page.rows[0].id).unwrap();
    assert_eq!(detail.event.line_number, 1);
    assert_eq!(detail.end_line_number, 8);
    assert_eq!(detail.event.fields.timestamp_ms, Some(1_760_000_000_123));
    let fields = detail.event.fields.json_fields.unwrap();
    assert_eq!(fields["audit.id"], "1760000000.1234:7");
    assert_eq!(fields["audit.node"], "lab-a");
    assert_eq!(fields["audit.recordTypes"], "SYSCALL, PATH, EOE, PROCTITLE");
    let raw_hex = [LINES[0], LINES[2], LINES[5], LINES[7]]
        .concat()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    assert_eq!(detail.raw_hex.as_deref(), Some(raw_hex.as_str()));
    let positions: Vec<_> = detail
        .raw_lines
        .unwrap()
        .into_iter()
        .map(|line| (line.line_number, line.byte_offset, line.text))
        .collect();
    for ((line, offset, text), index) in positions.into_iter().zip([0, 2, 5, 7]) {
        assert_eq!(line, index as u64 + 1);
        assert_eq!(
            offset,
            LINES[..index]
                .iter()
                .map(|line| line.len() as u64)
                .sum::<u64>()
        );
        assert_eq!(
            text,
            String::from_utf8_lossy(LINES[index]).trim_end_matches(['\r', '\n'])
        );
    }
    let malformed = engine.detail(4).unwrap();
    assert_eq!(malformed.event.fields.parse_status, ParseStatus::Unparsed);
    assert_eq!(malformed.raw_lines.unwrap()[0].line_number, 5);

    let second = file(LINES[2]);
    engine
        .import(second.path(), ParserMode::Auditd, &flag, |_| {})
        .unwrap();
    assert_eq!(engine.query(&query).unwrap().total, 2);
    for include_raw in [false, true] {
        let path = dir.path().join(format!("audit-{include_raw}.jsonl"));
        engine
            .export(
                &query,
                ExportFormat::JsonLines,
                include_raw,
                &path,
                &flag,
                |_| {},
            )
            .unwrap();
        let exported = std::fs::read_to_string(path).unwrap();
        let first: serde_json::Value =
            serde_json::from_str(exported.lines().next().unwrap()).unwrap();
        assert_eq!(first["event"].get("rawLines").is_some(), include_raw);
        if include_raw {
            assert_eq!(first["event"]["rawLines"][1]["lineNumber"], 3);
            assert!(first["event"]["raw"].as_str().unwrap().contains("\r\n"));
        }
    }
}

#[test]
fn gzip_offsets_address_decoded_bytes_and_checkpoint_mode_is_rejected() {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&LINES.concat()).unwrap();
    let compressed = file(&encoder.finish().unwrap());
    let flag = AtomicBool::new(false);
    let mut engine = Engine::new().unwrap();
    let dir = tempdir().unwrap();
    engine.save_case(&dir.path().join("audit.dfir")).unwrap();
    assert!(matches!(
        engine.import_resumable(compressed.path(), ParserMode::Auto, None, &flag, |_| {}),
        Err(EngineError::UnsupportedAuditdOptions)
    ));
    assert!(engine.pending_import().unwrap().is_none());
    let source = engine
        .import(compressed.path(), ParserMode::Auto, &flag, |_| {})
        .unwrap();
    assert!(source.compression.is_some());
    let detail = engine.detail(1).unwrap();
    assert_eq!(
        detail.raw_lines.unwrap()[1].byte_offset,
        (LINES[0].len() + LINES[1].len()) as u64,
    );
}

#[test]
fn cancellation_and_oversized_groups_leave_previous_sources_intact() {
    let mut engine = Engine::new().unwrap();
    let input = file(LINES[1]);
    let flag = AtomicBool::new(false);
    engine
        .import(input.path(), ParserMode::Auditd, &flag, |_| {})
        .unwrap();
    let cancelled = engine.import(input.path(), ParserMode::Auditd, &flag, |_| {
        flag.store(true, Ordering::Relaxed);
    });
    assert!(matches!(cancelled, Err(EngineError::Cancelled)));

    flag.store(false, Ordering::Relaxed);
    let oversized_line = [
        b"type=PATH msg=audit(1760000000.1234:22): x=".as_slice(),
        &vec![b'a'; MAX_LINE_BYTES / 2],
        b"\n",
    ]
    .concat();
    let oversized = file(&oversized_line.repeat(2));
    assert!(matches!(
        engine.import(oversized.path(), ParserMode::Auditd, &flag, |_| {}),
        Err(EngineError::RecordTooLong)
    ));
    assert_eq!(engine.case_summary().unwrap().sources.len(), 1);
    assert_eq!(
        engine
            .query(&Query {
                limit: PAGE_SIZE,
                ..Default::default()
            })
            .unwrap()
            .total,
        1,
    );
    engine
        .import(input.path(), ParserMode::Auditd, &flag, |_| {})
        .unwrap();
    assert_eq!(engine.detail(2).unwrap().event.source_id, 2);
}

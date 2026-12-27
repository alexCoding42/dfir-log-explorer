use crate::{EngineError, ParseStatus, ParsedFields, MAX_LINE_BYTES};
use chrono::{DateTime, SecondsFormat};
use duckdb::{params, Connection, Rows};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
};

pub(crate) const LOCATIONS: &str = "audit.lineLocations";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Location {
    pub line_number: u64,
    pub byte_offset: u64,
}

fn header(line: &[u8]) -> Option<regex::bytes::Captures<'_>> {
    static HEADER: OnceLock<regex::bytes::Regex> = OnceLock::new();
    HEADER
        .get_or_init(|| regex::bytes::RegexBuilder::new(
            r"^(?:node=(?<node>[^\s]+)[ \t]+)?type=(?<kind>[A-Z0-9_]+|UNKNOWN\[[0-9]+\])[ \t]+msg=audit\((?<seconds>[0-9]{1,19})(?:\.(?<fraction>[0-9]{1,9}))?:(?<serial>[0-9]{1,20})\):(?:[ \t]|\r?$)",
        ).unicode(false).build().expect("valid Linux Audit header"))
        .captures(line)
}

pub(crate) fn detected(prefix: &[u8]) -> bool {
    prefix
        .split(|&byte| byte == b'\n')
        .any(|line| header(line).is_some())
}

fn capture<'a>(header: &regex::bytes::Captures<'a>, name: &str) -> &'a str {
    header
        .name(name)
        .and_then(|part| std::str::from_utf8(part.as_bytes()).ok())
        .unwrap_or_default()
}

fn identifier(header: &regex::bytes::Captures<'_>) -> String {
    let seconds = capture(header, "seconds").trim_start_matches('0');
    let fraction = capture(header, "fraction").trim_end_matches('0');
    let serial = capture(header, "serial").trim_start_matches('0');
    format!(
        "{}.{}:{}",
        if seconds.is_empty() { "0" } else { seconds },
        if fraction.is_empty() { "0" } else { fraction },
        if serial.is_empty() { "0" } else { serial },
    )
}

pub(crate) struct Stage {
    pub bytes: u64,
    pub lines: u64,
    pub input: BufReader<File>,
}

pub(crate) fn stage(
    connection: &Connection,
    reader: &mut BufReader<File>,
    cancelled: &AtomicBool,
    hash: &mut Sha256,
    mut progress: impl FnMut(u64, u64),
) -> Result<Stage, EngineError> {
    connection.execute_batch(
        "CREATE TEMP TABLE audit_records (
            event_key BLOB, line_number BIGINT, byte_offset BIGINT, size BIGINT
        );",
    )?;
    let mut records = connection.appender("audit_records")?;
    // Grouping can read any indexed offset from the same bytes we hashed.
    let mut snapshot = BufWriter::with_capacity(256 * 1024, tempfile::tempfile()?);
    let (mut bytes, mut lines) = (0, 0);
    let mut line = Vec::new();
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err(EngineError::Cancelled);
        }
        line.clear();
        crate::records::read_line(reader, &mut line)?;
        if line.is_empty() {
            break;
        }
        hash.update(&line);
        snapshot.write_all(&line)?;
        let key = header(line.strip_suffix(b"\n").unwrap_or(&line)).map(|header| {
            let mut key = header
                .name("node")
                .map_or_else(Vec::new, |node| node.as_bytes().to_vec());
            key.push(b' ');
            key.extend_from_slice(identifier(&header).as_bytes());
            key
        });
        lines += 1;
        records.append_row(params![key, lines as i64, bytes as i64, line.len() as i64])?;
        bytes += line.len() as u64;
        progress(bytes, lines);
    }
    records.flush()?;
    let mut snapshot = snapshot.into_inner().map_err(|error| error.into_error())?;
    snapshot.seek(SeekFrom::Start(0))?;
    Ok(Stage {
        bytes,
        lines,
        input: BufReader::with_capacity(256 * 1024, snapshot),
    })
}

pub(crate) const GROUPED_RECORDS: &str = "
    SELECT min(line_number) OVER (
        PARTITION BY event_key, CASE WHEN event_key IS NULL THEN line_number END
    ) AS first_line, line_number, byte_offset, size
    FROM audit_records ORDER BY first_line, line_number";

pub(crate) struct Position {
    first_line: i64,
    location: Location,
    size: usize,
}

pub(crate) fn next_position(rows: &mut Rows<'_>) -> duckdb::Result<Option<Position>> {
    rows.next()?
        .map(|row| {
            Ok(Position {
                first_line: row.get(0)?,
                location: Location {
                    line_number: row.get::<_, i64>(1)? as u64,
                    byte_offset: row.get::<_, i64>(2)? as u64,
                },
                size: row.get::<_, i64>(3)? as usize,
            })
        })
        .transpose()
}

pub(crate) fn read_group(
    reader: &mut BufReader<File>,
    cursor: &mut i64,
    buffer: &mut Vec<u8>,
    rows: &mut Rows<'_>,
    next: &mut Option<Position>,
    cancelled: &AtomicBool,
) -> Result<Option<Vec<Location>>, EngineError> {
    buffer.clear();
    let Some(first) = next.take() else {
        return Ok(None);
    };
    let first_line = first.first_line;
    let mut position = first;
    let mut locations = Vec::new();
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err(EngineError::Cancelled);
        }
        let offset = position.location.byte_offset as i64;
        if offset != *cursor {
            reader.seek_relative(offset - *cursor)?;
        }
        let size = buffer.len() + position.size;
        if size > MAX_LINE_BYTES {
            return Err(EngineError::RecordTooLong);
        }
        let start = buffer.len();
        buffer.resize(size, 0);
        reader.read_exact(&mut buffer[start..])?;
        *cursor = offset + position.size as i64;
        locations.push(position.location);
        match next_position(rows)? {
            Some(following) if following.first_line == first_line => position = following,
            following => {
                *next = following;
                return Ok(Some(locations));
            }
        }
    }
}

pub(crate) fn fields(raw: &[u8], locations: Vec<Location>) -> ParsedFields {
    let mut fields = ParsedFields {
        parser: "auditd".into(),
        ..Default::default()
    };
    let mut attributes = serde_json::Map::new();
    attributes.insert(LOCATIONS.into(), serde_json::json!(locations));
    let mut headers = raw.split(|&byte| byte == b'\n').filter_map(header);
    if let Some(first) = headers.next() {
        let mut kinds = vec![capture(&first, "kind")];
        for value in headers {
            let kind = capture(&value, "kind");
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        let id = identifier(&first);
        let node = first
            .name("node")
            .map(|node| String::from_utf8_lossy(node.as_bytes()));
        attributes.insert("audit.id".into(), id.into());
        attributes.insert("audit.recordTypes".into(), kinds.join(", ").into());
        if let Some(node) = node {
            attributes.insert("audit.node".into(), node.as_ref().into());
        }
        let seconds = capture(&first, "seconds").parse::<i64>();
        let fraction = capture(&first, "fraction");
        let nanos =
            fraction.parse::<u32>().unwrap_or_default() * 10u32.pow(9 - fraction.len() as u32);
        if let Some(time) = seconds
            .ok()
            .and_then(|seconds| DateTime::from_timestamp(seconds, nanos))
        {
            fields.timestamp = Some(time.to_rfc3339_opts(SecondsFormat::AutoSi, true));
            fields.timestamp_ms = Some(time.timestamp_millis());
            fields.parse_status = ParseStatus::Parsed;
        } else {
            fields.parse_status = ParseStatus::Partial;
            fields.parse_error =
                Some("Linux Audit timestamp is outside the supported range.".into());
        }
    } else {
        fields.parse_error = Some(
            "Missing or invalid Linux Audit record header. The original line is preserved.".into(),
        );
    }
    fields.json_fields = Some(attributes);
    fields
}

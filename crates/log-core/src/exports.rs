use crate::{engine::event_detail, Engine, EngineError, Query, SourceSummary};
use duckdb::params_from_iter;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::{BufWriter, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportFormat {
    Csv,
    JsonLines,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportProgress {
    pub events_written: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsonLine<'a> {
    schema_version: u32,
    source: &'a SourceSummary,
    event: &'a serde_json::Value,
}

impl Engine {
    /// Export all matching results, ignoring pagination. No external SQL access.
    #[allow(clippy::too_many_arguments)]
    pub fn export(
        &self,
        query: &Query,
        format: ExportFormat,
        include_raw: bool,
        path: &Path,
        cancelled: &AtomicBool,
        mut progress: impl FnMut(ExportProgress),
    ) -> Result<u64, EngineError> {
        let (predicate, values) = query.predicate_with_json(self.has_json_attributes)?;
        if cancelled.load(Ordering::Relaxed) {
            return Err(EngineError::ExportCancelled);
        }
        let sources: HashMap<_, _> = self
            .case_summary()?
            .sources
            .into_iter()
            .map(|source| (source.id, source))
            .collect();
        let direction = if query.descending { "DESC" } else { "ASC" };
        let evidence = if include_raw {
            "message, raw"
        } else {
            // Only multiline text readers need raw bytes to validate or
            // calculate the original final line when raw content is omitted.
            "'', CASE WHEN parser IN ('auditd', 'modsecurity') THEN raw ELSE ''::BLOB END"
        };
        let mut statement = self.connection()?.prepare(&format!(
            "SELECT id, line_number, byte_offset, '' AS preview, parser, timestamp, timestamp_ms, source_ip, method, path, protocol, status, response_bytes, referrer, user_agent, parse_error, parse_status, source_id, json_fields, {evidence} FROM events WHERE {predicate} ORDER BY events.{} {direction} NULLS LAST, id ASC", query.sort_by.sql()))?;
        let mut rows = statement.query(params_from_iter(values.iter()))?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
        let mut writer = BufWriter::new(temporary.as_file_mut());
        let mut count = 0u64;
        progress(ExportProgress { events_written: 0 });
        // CSV keeps full structured metadata in JSON cells; quoting never changes values.
        if matches!(format, ExportFormat::Csv) {
            writer.write_all(b"schema_version,source_json,event_json\r\n")?;
        }
        while let Some(row) = rows.next()? {
            if cancelled.load(Ordering::Relaxed) {
                return Err(EngineError::ExportCancelled);
            }
            let bytes: Vec<u8> = row.get(20)?;
            let detail = event_detail(row, &bytes)?;
            let source = sources
                .get(&detail.event.source_id)
                .ok_or(EngineError::UnsupportedCase)?;
            let mut event =
                serde_json::to_value(&detail).map_err(|_| EngineError::UnsupportedCase)?;
            let object = event.as_object_mut().ok_or(EngineError::UnsupportedCase)?;
            object.remove("preview");
            if detail.decoded_xml.is_some() {
                for key in ["lineNumber", "endLineNumber", "byteOffset", "raw", "rawHex"] {
                    object.remove(key);
                }
                if !include_raw {
                    object.remove("decodedXml");
                }
            } else if include_raw {
                // Preserve terminators too, unlike the inspector's display text.
                object.insert(
                    "raw".into(),
                    String::from_utf8_lossy(&bytes).into_owned().into(),
                );
            } else {
                object.remove("raw");
                object.remove("rawHex");
                object.remove("rawLines");
            }
            match format {
                ExportFormat::JsonLines => {
                    serde_json::to_writer(
                        &mut writer,
                        &JsonLine {
                            schema_version: 1,
                            source,
                            event: &event,
                        },
                    )
                    .map_err(std::io::Error::other)?;
                    writer.write_all(b"\n")?;
                }
                ExportFormat::Csv => {
                    let source_json =
                        serde_json::to_string(source).map_err(std::io::Error::other)?;
                    let event_json =
                        serde_json::to_string(&event).map_err(std::io::Error::other)?;
                    writeln!(
                        writer,
                        "1,\"{}\",\"{}\"\r",
                        source_json.replace('"', "\"\""),
                        event_json.replace('"', "\"\"")
                    )?;
                }
            }
            count += 1;
            if count.is_multiple_of(500) {
                progress(ExportProgress {
                    events_written: count,
                });
            }
        }
        writer.flush()?;
        drop(writer);
        if cancelled.load(Ordering::Relaxed) {
            return Err(EngineError::ExportCancelled);
        }
        temporary.as_file().sync_all()?;
        if cancelled.load(Ordering::Relaxed) {
            return Err(EngineError::ExportCancelled);
        }
        temporary
            .persist_noclobber(path)
            .map_err(|e| EngineError::Io(e.error))?;
        progress(ExportProgress {
            events_written: count,
        });
        Ok(count)
    }
}

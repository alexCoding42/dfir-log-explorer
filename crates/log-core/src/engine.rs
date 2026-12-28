use crate::{
    case_connection::CaseConnection, parse_line, query::statistics, ParseStatus, ParsedFields,
    ParserMode, ProfileRevision, ProfileSelection, Query, Statistics,
};
use duckdb::{params, params_from_iter, types::Value, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tempfile::TempDir;
use thiserror::Error;

pub const MAX_LINE_BYTES: usize = 1024 * 1024;
pub const PAGE_SIZE: u32 = 500;

// List responses are previews, including extracted strings. The full fields
// are returned only by detail(), so a long URL/agent cannot inflate a page IPC.
const LIST_COLUMNS: &str = "id, line_number, byte_offset, substring(message, 1, 240), parser,
    timestamp, timestamp_ms, substring(source_ip, 1, 160), substring(method, 1, 32),
    substring(path, 1, 240), substring(protocol, 1, 32), status, response_bytes,
    substring(referrer, 1, 240), substring(user_agent, 1, 240), substring(parse_error, 1, 512),
    parse_status, source_id, CASE WHEN parser = 'evtx' THEN json_fields END AS json_fields";

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("Invalid or truncated gzip source. Import was not published.")]
    InvalidCompression,
    #[error("Gzip decoded data exceeds the 10 GiB limit.")]
    DecompressionLimit,
    #[error("Export cancelled. No output file was published.")]
    ExportCancelled,
    #[error("Save the case before starting a resumable import.")]
    ResumeRequiresSavedCase,
    #[error("An incomplete import exists. Resume it with its original file or discard it first.")]
    PendingImportExists,
    #[error(
        "Invalid or incompatible ingestion checkpoint. Discard the incomplete import to continue."
    )]
    InvalidCheckpoint,
    #[error("Import paused. Committed checkpoints were retained; incomplete events remain hidden. Resume with the original file.")]
    ImportPaused,
    #[error("Invalid parsing profile: {0}")]
    InvalidProfile(String),
    #[error("The parsing profile is missing, malformed or has an unsupported definition/storage version.")]
    UnsupportedProfile,
    #[error("This profile changed. Load its latest revision before saving a new version.")]
    ProfileConflict,
    #[error("Profile storage limit: 50 profiles, 20 revisions per profile, 200 revisions per case and 16 KiB per definition.")]
    ProfileStorageLimit,
    #[error(
        "Preview accepts at most 64 KiB of UTF-8 text and 100 physical lines. Shorten the log text."
    )]
    ProfilePreviewLimit,
    #[error("Unable to read the selected file or local session storage.")]
    Io(#[from] std::io::Error),
    #[error("The local analysis database could not complete the operation.")]
    Database(#[from] duckdb::Error),
    #[error("Import cancelled. No events from this import were kept.")]
    Cancelled,
    #[error(
        "A line exceeds the 1 MiB safety limit. Import was rolled back; the source is unchanged."
    )]
    LineTooLong,
    #[error("A multiline event exceeds the 1 MiB safety limit. Import was rolled back; the source is unchanged.")]
    RecordTooLong,
    #[error("The source changed during import. Import was rolled back; retry with a stable copy.")]
    SourceChanged,
    #[error("Select a regular file, not a directory or device.")]
    NotRegularFile,
    #[error("Supported sources are text logs, gzip text logs and standalone EVTX files.")]
    UnsupportedFormat,
    #[error("Invalid, truncated or unreadable Windows EVTX source. Import was not published.")]
    InvalidEvtx,
    #[error("EVTX requires an uncompressed file and a regular import without checkpoints.")]
    UnsupportedEvtxOptions,
    #[error("Linux Audit records are grouped across the source. Use a regular import without checkpoints.")]
    UnsupportedAuditdOptions,
    #[error("Decoded EVTX event XML exceeds 1 MiB. Import was not published.")]
    EvtxRecordTooLarge,
    #[error("Invalid query: use a 1–500 limit, nonnegative offset, values up to 4096 characters, and a valid increasing time range.")]
    InvalidQuery,
    #[error("Invalid saved search: use a unique name of 1–120 characters and a valid query; at most 200 searches per case.")]
    InvalidSavedSearch,
    #[error("This search definition exceeds the 128 KiB storage limit. Shorten its filters before saving.")]
    SavedSearchTooLarge,
    #[error("The saved search is missing, malformed or has an unsupported definition version.")]
    UnsupportedSavedSearch,
    #[error("This search refers to an unavailable source. Its filters have not been applied.")]
    SavedSearchSourceMissing,
    #[error("The selected event does not exist in this session.")]
    EventNotFound,
    #[error("The selected file is not a supported DFIR case (schema version 1 required).")]
    UnsupportedCase,
    #[error("The original line positions for this Linux Audit event are inconsistent.")]
    InvalidAuditProvenance,
    #[error("A case already exists at this location. Choose a new filename; existing files are never overwritten.")]
    CaseExists,
    #[error("This case is already saved. Open it by its current filename.")]
    AlreadySaved,
    #[error("The case was saved, but could not be opened. Open the saved file again to continue.")]
    SavedCaseReopen,
    #[error("The case connection is unavailable after reopening local storage. The original case file is retained.")]
    CaseUnavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgress {
    pub bytes_read: u64,
    pub total_bytes: u64,
    pub lines_read: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub records_read: Option<u64>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceSummary {
    pub id: u64,
    pub name: String,
    pub provenance: String,
    pub parser_mode: ParserMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<ProfileRevision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compression: Option<crate::CompressionInfo>,
    pub partial_events: u64,
    pub unparsed_events: u64,
    pub total_bytes: u64,
    pub total_events: u64,
    #[serde(default)]
    pub total_lines: u64,
    pub parsed_events: u64,
    pub text_events: u64,
    pub warning_events: u64,
    pub sha256: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseSummary {
    pub name: String,
    pub path: Option<String>,
    pub sources: Vec<SourceSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventRow {
    pub source_id: u64,
    pub id: u64,
    pub line_number: u64,
    pub byte_offset: u64,
    pub preview: String,
    #[serde(flatten)]
    pub fields: ParsedFields,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventDetail {
    #[serde(flatten)]
    pub event: EventRow,
    pub end_line_number: u64,
    pub raw: String,
    pub raw_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decoded_xml: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_lines: Option<Vec<OriginalLine>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OriginalLine {
    pub line_number: u64,
    pub byte_offset: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryPage {
    pub statistics: Statistics,
    pub rows: Vec<EventRow>,
    pub total: u64,
    pub offset: u64,
    pub limit: u32,
    pub elapsed_ms: u64,
}

/// One local, disk-backed database per case. A single owner
/// serializes access; the desktop layer runs all operations off the UI thread.
type StatisticsCache = std::collections::VecDeque<(String, Vec<Value>, Statistics)>;

pub struct Engine {
    statistics_cache: std::cell::RefCell<StatisticsCache>,
    page_cache: std::cell::RefCell<std::collections::VecDeque<(String, QueryPage)>>,
    connection: Option<CaseConnection>,
    _storage: Option<TempDir>,
    database_path: PathBuf,
    case_name: String,
    pub(crate) has_json_attributes: bool,
}

impl Engine {
    pub fn new() -> Result<Self, EngineError> {
        let storage = tempfile::Builder::new()
            .prefix("dfir-log-explorer-")
            .tempdir()?;
        let path = storage.path().join("session.duckdb");
        let connection = Self::connect(&path)?;
        connection.execute_batch(
            "BEGIN;
             CREATE TABLE case_meta (schema_version INTEGER, name VARCHAR);
             INSERT INTO case_meta VALUES (1, 'Temporary case');
             CREATE TABLE sources (id BIGINT PRIMARY KEY, summary VARCHAR);
             CREATE TABLE event_attributes (event_id BIGINT, key VARCHAR, value VARCHAR);
             CREATE TABLE events (
                id BIGINT, line_number BIGINT, byte_offset BIGINT, raw BLOB,
                message VARCHAR, parser VARCHAR, timestamp VARCHAR, timestamp_ms BIGINT,
                source_ip VARCHAR, method VARCHAR, path VARCHAR, protocol VARCHAR,
                status INTEGER, response_bytes BIGINT, referrer VARCHAR, user_agent VARCHAR,
                parse_error VARCHAR, parse_status VARCHAR, source_id BIGINT, json_fields VARCHAR
             ); COMMIT;",
        )?;
        Ok(Self {
            statistics_cache: std::cell::RefCell::new(StatisticsCache::new()),
            page_cache: std::cell::RefCell::new(std::collections::VecDeque::new()),
            connection: Some(connection),
            _storage: Some(storage),
            database_path: path,
            case_name: "Temporary case".into(),
            has_json_attributes: false,
        })
    }

    pub(crate) fn connection(&self) -> Result<&Connection, EngineError> {
        self.connection
            .as_deref()
            .ok_or(EngineError::CaseUnavailable)
    }

    fn connect(path: &Path) -> Result<CaseConnection, EngineError> {
        let connection = CaseConnection::open(path)?;
        connection.execute_batch(
            "SET autoinstall_known_extensions = false;
            SET autoload_known_extensions = false; SET allow_community_extensions = false;
            SET lock_configuration = true;",
        )?;
        Ok(connection)
    }

    /// Open only an existing case. Never initialize or migrate an unknown file.
    pub fn open_case(path: &Path) -> Result<Self, EngineError> {
        if !std::fs::metadata(path)?.is_file() {
            return Err(EngineError::NotRegularFile);
        }
        let connection = Self::connect(path)?;
        let name = validate_case_schema(&connection).map_err(|_| EngineError::UnsupportedCase)?;
        let has_json_attributes = connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM event_attributes LIMIT 1)",
            [],
            |row| row.get(0),
        )?;
        let engine = Self {
            statistics_cache: std::cell::RefCell::new(StatisticsCache::new()),
            page_cache: std::cell::RefCell::new(std::collections::VecDeque::new()),
            connection: Some(connection),
            _storage: None,
            database_path: path.to_path_buf(),
            case_name: name,
            has_json_attributes,
        };
        engine.case_summary()?;
        engine.parsing_profiles()?;
        Ok(engine)
    }

    /// Promote the complete temporary case, including raw bytes and provenance.
    /// Existing files are never overwritten. Subsequent imports commit to disk.
    pub fn save_case(&mut self, path: &Path) -> Result<CaseSummary, EngineError> {
        if self._storage.is_none() {
            return Err(EngineError::AlreadySaved);
        }
        if self.connection.is_none() {
            self.connection = Some(Self::connect(&self.database_path)?);
        }
        self.connection()?.execute_batch("CHECKPOINT;")?;
        if path.try_exists()? {
            return Err(EngineError::CaseExists);
        }
        let parent = path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut destination = tempfile::NamedTempFile::new_in(parent)?;
        // DuckDB holds an exclusive database-file handle on Windows. A
        // checkpoint alone does not permit a second reader, so release it for
        // the snapshot, then restore the current case before propagating errors.
        drop(self.connection.take());
        let copied = File::open(&self.database_path)
            .and_then(|mut source| std::io::copy(&mut source, destination.as_file_mut()));
        self.connection = Some(Self::connect(&self.database_path)?);
        copied?;
        let destination = destination.into_temp_path();
        let staged = Self::open_case(&destination)?;
        let case_name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        staged
            .connection()?
            .execute("UPDATE case_meta SET name = ?", params![case_name])?;
        staged.connection()?.execute_batch("CHECKPOINT;")?;
        drop(staged);
        std::fs::OpenOptions::new()
            .write(true)
            .open(&destination)?
            .sync_all()?;
        destination.persist_noclobber(path).map_err(|error| {
            if error.error.kind() == std::io::ErrorKind::AlreadyExists {
                EngineError::CaseExists
            } else {
                EngineError::Io(error.error)
            }
        })?;
        let saved = Self::open_case(path).map_err(|_| EngineError::SavedCaseReopen)?;
        let summary = saved
            .case_summary()
            .map_err(|_| EngineError::SavedCaseReopen)?;
        *self = saved;
        Ok(summary)
    }

    fn import_evtx(
        &mut self,
        path: &Path,
        input: BufReader<File>,
        identity: Option<(&str, &str)>,
        cancelled: &AtomicBool,
        mut progress: impl FnMut(ImportProgress),
    ) -> Result<SourceSummary, EngineError> {
        let started = Instant::now();
        let before = input.get_ref().metadata()?;
        let total_bytes = before.len();
        let mut report = |bytes_read, records_read| {
            progress(ImportProgress {
                bytes_read,
                total_bytes,
                lines_read: 0,
                records_read: Some(records_read),
                elapsed_ms: started.elapsed().as_millis() as u64,
            })
        };
        report(0, 0);
        let (snapshot, sha256) = crate::compression::snapshot(input, total_bytes, cancelled)?;
        let mut parser = crate::evtx::reader(BufReader::new(snapshot), total_bytes)?;
        let connection = self.connection()?;
        let source_id: i64 =
            connection.query_row("SELECT coalesce(max(id), 0) + 1 FROM sources", [], |row| {
                row.get(0)
            })?;
        let mut id: i64 =
            connection.query_row("SELECT coalesce(max(id), 0) FROM events", [], |row| {
                row.get(0)
            })?;
        let mut count = 0;
        let mut warnings = 0;
        let mut last_progress = Instant::now();
        connection.execute_batch("BEGIN TRANSACTION;")?;
        let result = (|| {
            let mut events = connection.appender("events")?;
            let mut attributes = connection.appender("event_attributes")?;
            let mut records = parser.records();
            loop {
                if cancelled.load(Ordering::Relaxed) {
                    return Err(EngineError::Cancelled);
                }
                let Some(record) = records.next() else { break };
                let record = record.map_err(|_| EngineError::InvalidEvtx)?;
                let fields = crate::evtx::event_fields(&record)?;
                id += 1;
                count += 1;
                warnings += u64::from(fields.parse_error.is_some());
                index_attributes(&mut attributes, id, &fields)?;
                let json_fields = fields
                    .json_fields
                    .map(|object| serde_json::Value::Object(object).to_string());
                // EVTX events have no text line, original per-record text bytes or byte offset.
                events.append_row(params![
                    id,
                    0i64,
                    0i64,
                    &[] as &[u8],
                    record.data,
                    fields.parser,
                    fields.timestamp,
                    fields.timestamp_ms,
                    Option::<String>::None,
                    Option::<String>::None,
                    Option::<String>::None,
                    Option::<String>::None,
                    Option::<i32>::None,
                    Option::<i64>::None,
                    Option::<String>::None,
                    Option::<String>::None,
                    fields.parse_error,
                    fields.parse_status.as_str(),
                    source_id,
                    json_fields,
                ])?;
                if last_progress.elapsed() >= Duration::from_millis(100) {
                    report(0, count);
                    last_progress = Instant::now();
                }
            }
            events.flush()?;
            attributes.flush()?;
            drop(events);
            drop(attributes);
            let after = std::fs::metadata(path)?;
            if before.len() != after.len()
                || before.modified().ok() != after.modified().ok()
                || crate::compression::digest(path, cancelled)? != sha256
            {
                return Err(EngineError::SourceChanged);
            }
            let summary = SourceSummary {
                id: source_id as u64,
                name: identity.map_or_else(
                    || {
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    },
                    |(name, _)| name.into(),
                ),
                provenance: identity.map_or_else(
                    || path.to_string_lossy().into_owned(),
                    |(_, provenance)| provenance.into(),
                ),
                parser_mode: ParserMode::Evtx,
                profile: None,
                compression: None,
                partial_events: warnings,
                unparsed_events: 0,
                total_bytes,
                total_events: count,
                total_lines: 0,
                parsed_events: count - warnings,
                text_events: 0,
                warning_events: warnings,
                sha256,
                elapsed_ms: started.elapsed().as_millis() as u64,
            };
            let serialized =
                serde_json::to_string(&summary).map_err(|_| EngineError::UnsupportedCase)?;
            connection.execute(
                "INSERT INTO sources VALUES (?, ?)",
                params![source_id, serialized],
            )?;
            if cancelled.load(Ordering::Relaxed) {
                return Err(EngineError::Cancelled);
            }
            connection.execute_batch("COMMIT;")?;
            Ok(summary)
        })();
        let summary = match result {
            Ok(summary) => summary,
            Err(error) => {
                connection.execute_batch("ROLLBACK;")?;
                return Err(error);
            }
        };
        self.has_json_attributes |= count > 0;
        self.statistics_cache.borrow_mut().clear();
        self.page_cache.borrow_mut().clear();
        report(total_bytes, count);
        Ok(summary)
    }

    pub fn case_summary(&self) -> Result<CaseSummary, EngineError> {
        let mut statement = self
            .connection()?
            .prepare("SELECT id, summary FROM sources ORDER BY id")?;
        let serialized = statement
            .query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let sources = serialized
            .iter()
            .map(|(id, value)| {
                let source: SourceSummary =
                    serde_json::from_str(value).map_err(|_| EngineError::UnsupportedCase)?;
                if *id <= 0 || source.id != *id as u64 {
                    return Err(EngineError::UnsupportedCase);
                }
                Ok(source)
            })
            .collect::<Result<Vec<SourceSummary>, _>>()?;
        for source in &sources {
            match (&source.profile, source.parser_mode) {
                (Some(profile), ParserMode::Custom) => profile.validate()?,
                (None, ParserMode::Custom) | (Some(_), _) => {
                    return Err(EngineError::UnsupportedProfile)
                }
                _ => {}
            }
        }
        Ok(CaseSummary {
            name: self.case_name.clone(),
            path: if self._storage.is_none() {
                Some(self.database_path.to_string_lossy().into_owned())
            } else {
                None
            },
            sources,
        })
    }

    /// Append a source atomically. Text sources retain the original record bytes.
    /// EVTX sources retain decoded XML and the source identity.
    pub fn import(
        &mut self,
        path: &Path,
        mode: ParserMode,
        cancelled: &AtomicBool,
        progress: impl FnMut(ImportProgress),
    ) -> Result<SourceSummary, EngineError> {
        self.import_with_identity(path, mode, cancelled, progress, None)
    }

    pub fn import_with_identity(
        &mut self,
        path: &Path,
        mode: ParserMode,
        cancelled: &AtomicBool,
        progress: impl FnMut(ImportProgress),
        identity: Option<(&str, &str)>,
    ) -> Result<SourceSummary, EngineError> {
        if mode == ParserMode::Custom {
            return Err(EngineError::UnsupportedProfile);
        }
        self.import_selected(path, mode, cancelled, progress, identity, None, false)
    }

    pub fn import_with_profile(
        &mut self,
        path: &Path,
        selection: ProfileSelection,
        cancelled: &AtomicBool,
        progress: impl FnMut(ImportProgress),
    ) -> Result<SourceSummary, EngineError> {
        let profile = self.profile_revision(selection)?;
        self.import_selected(
            path,
            ParserMode::Custom,
            cancelled,
            progress,
            None,
            Some(profile),
            false,
        )
    }

    /// A single durable, hidden staging import per saved case. Resumes use the
    /// stored parser revision, never a later edit from the current profile list.
    pub fn import_resumable(
        &mut self,
        path: &Path,
        mode: ParserMode,
        selection: Option<ProfileSelection>,
        cancelled: &AtomicBool,
        progress: impl FnMut(ImportProgress),
    ) -> Result<SourceSummary, EngineError> {
        if self._storage.is_some() {
            return Err(EngineError::ResumeRequiresSavedCase);
        }
        let pending = self.pending_import()?;
        let (mode, profile) = if let Some(state) = pending {
            (state.mode, state.profile)
        } else {
            match (mode, selection) {
                (ParserMode::Custom, Some(selection)) => {
                    (mode, Some(self.profile_revision(selection)?))
                }
                (ParserMode::Custom, None) | (_, Some(_)) => {
                    return Err(EngineError::UnsupportedProfile)
                }
                (_, None) => (mode, None),
            }
        };
        self.import_selected(path, mode, cancelled, progress, None, profile, true)
    }

    #[allow(clippy::too_many_arguments)]
    fn import_selected(
        &mut self,
        path: &Path,
        mode: ParserMode,
        cancelled: &AtomicBool,
        mut progress: impl FnMut(ImportProgress),
        identity: Option<(&str, &str)>,
        profile: Option<ProfileRevision>,
        resumable: bool,
    ) -> Result<SourceSummary, EngineError> {
        let existing = self.pending_import()?;
        if existing.is_some() && !resumable {
            return Err(EngineError::PendingImportExists);
        }
        let original_path = path;
        if !std::fs::metadata(path)?.is_file() {
            return Err(EngineError::NotRegularFile);
        }
        let original = File::open(path)?;
        let original_metadata = original.metadata()?;
        if !original_metadata.is_file() {
            return Err(EngineError::NotRegularFile);
        }
        let mut reader = BufReader::with_capacity(256 * 1024, original);
        let decoded = if mode == ParserMode::Evtx {
            None
        } else {
            crate::compression::decode(
                &mut reader,
                original_metadata.len(),
                cancelled,
                crate::MAX_DECODED_BYTES,
            )?
        };
        let compression = if let Some((file, info)) = decoded {
            reader = BufReader::with_capacity(256 * 1024, file);
            Some(info)
        } else {
            None
        };
        let original_name = original_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let original_provenance = original_path.to_string_lossy().into_owned();
        let identity = identity.or(Some((&original_name, &original_provenance)));
        let compiled = profile
            .as_ref()
            .map(|p| p.definition.compile())
            .transpose()?;
        let total_bytes = reader.get_ref().metadata()?.len();
        let started = Instant::now();
        let mut last_progress = Instant::now();
        let signature = reader.fill_buf()?;
        if mode == ParserMode::Evtx
            || (mode == ParserMode::Auto
                && (signature.starts_with(crate::evtx::SIGNATURE)
                    || original_path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("evtx"))))
        {
            if resumable || compression.is_some() || signature.starts_with(b"\x1f\x8b") {
                return Err(EngineError::UnsupportedEvtxOptions);
            }
            if !signature.starts_with(crate::evtx::SIGNATURE) {
                return Err(EngineError::InvalidEvtx);
            }
            return self.import_evtx(original_path, reader, identity, cancelled, progress);
        }
        if signature.starts_with(b"\x1f\x8b")
            || signature.starts_with(b"PK\x03\x04")
            || signature.starts_with(crate::evtx::SIGNATURE)
            || signature.starts_with(b"\xff\xfe")
            || signature.starts_with(b"\xfe\xff")
        {
            return Err(EngineError::UnsupportedFormat);
        }
        let mode =
            if mode == ParserMode::Auto && existing.is_none() && crate::auditd::detected(signature)
            {
                ParserMode::Auditd
            } else {
                mode
            };
        let auditd = mode == ParserMode::Auditd;
        if auditd && resumable {
            return Err(EngineError::UnsupportedAuditdOptions);
        }
        let full_hash = if !resumable {
            None
        } else if compression.is_some() {
            let digest = crate::compression::digest_reader(&mut reader, cancelled)?;
            reader.rewind()?;
            Some(digest)
        } else {
            let (snapshot, digest) = crate::compression::snapshot(reader, total_bytes, cancelled)?;
            reader = BufReader::with_capacity(256 * 1024, snapshot);
            Some(digest)
        };
        let mut has_attributes = false;
        let mut buffer = Vec::with_capacity(4096);
        let mut pending = None;
        let mut events = 0u64;
        let mut hash = Sha256::new();
        let (
            mut bytes_read,
            mut lines,
            mut parsed,
            mut text,
            mut warnings,
            mut partial,
            mut unparsed,
        ) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64);

        let mut source_id: i64 = self.connection()?.query_row(
            "SELECT coalesce(max(id), 0) + 1 FROM sources",
            [],
            |row| row.get(0),
        )?;
        let mut first_id: i64 =
            self.connection()?
                .query_row("SELECT coalesce(max(id), 0) FROM events", [], |row| {
                    row.get(0)
                })?;
        let mut checkpoint = if resumable {
            if let Some(state) = existing {
                if state.path != original_provenance
                    || state.total_bytes != total_bytes
                    || Some(&state.sha256) != full_hash.as_ref()
                    || state.compression != compression
                {
                    return Err(EngineError::SourceChanged);
                }
                Some(state)
            } else {
                let state = crate::PendingImport {
                    version: 1,
                    path: original_provenance.clone(),
                    mode,
                    profile: profile.clone(),
                    compression: compression.clone(),
                    sha256: full_hash.clone().unwrap_or_default(),
                    total_bytes,
                    source_id,
                    first_id,
                    bytes_read: 0,
                    lines: 0,
                    events: 0,
                    parsed: 0,
                    partial: 0,
                    unparsed: 0,
                    text: 0,
                    warnings: 0,
                };
                self.connection()?.execute_batch("BEGIN; CREATE TABLE ingestion_events AS SELECT * FROM events WHERE false; CREATE TABLE ingestion_attributes AS SELECT * FROM event_attributes WHERE false; CREATE TABLE ingestion_checkpoint (state VARCHAR);")?;
                let written = self.write_checkpoint(&state);
                if let Err(error) = written {
                    self.connection()?.execute_batch("ROLLBACK;")?;
                    return Err(error);
                }
                self.connection()?.execute_batch("COMMIT;")?;
                Some(state)
            }
        } else {
            None
        };
        if let Some(state) = &checkpoint {
            source_id = state.source_id;
            first_id = state.first_id;
            bytes_read = state.bytes_read;
            lines = state.lines;
            events = state.events;
            parsed = state.parsed;
            partial = state.partial;
            unparsed = state.unparsed;
            text = state.text;
            warnings = state.warnings;
            self.verify_checkpoint_prefix(&mut reader, state, cancelled)?;
        }
        let events_table = if resumable {
            "ingestion_events"
        } else {
            "events"
        };
        let attributes_table = if resumable {
            "ingestion_attributes"
        } else {
            "event_attributes"
        };
        self.connection()?.execute_batch("BEGIN TRANSACTION;")?;
        let result = (|| {
            progress(ImportProgress {
                bytes_read,
                total_bytes,
                lines_read: lines,
                records_read: None,
                elapsed_ms: 0,
            });
            let connection = self.connection()?;
            let mut audit_snapshot = None;
            let mut audit_statement = if auditd {
                let stage = crate::auditd::stage(
                    connection,
                    &mut reader,
                    cancelled,
                    &mut hash,
                    |bytes_read, lines_read| {
                        if last_progress.elapsed() >= Duration::from_millis(100) {
                            progress(ImportProgress {
                                bytes_read,
                                total_bytes,
                                lines_read,
                                records_read: None,
                                elapsed_ms: started.elapsed().as_millis() as u64,
                            });
                            last_progress = Instant::now();
                        }
                    },
                )?;
                bytes_read = stage.bytes;
                lines = stage.lines;
                audit_snapshot = Some(stage.input);
                Some(connection.prepare(crate::auditd::GROUPED_RECORDS)?)
            } else {
                None
            };
            let mut audit_rows = audit_statement
                .as_mut()
                .map(|statement| statement.query([]))
                .transpose()?;
            let mut next_audit_position = audit_rows
                .as_mut()
                .map(crate::auditd::next_position)
                .transpose()?
                .flatten();
            let mut audit_cursor = 0;
            let mut appender = connection.appender(events_table)?;
            let mut attributes = connection.appender(attributes_table)?;
            loop {
                if cancelled.load(Ordering::Relaxed) {
                    return Err(EngineError::Cancelled);
                }
                let (first_line, byte_offset, audit_locations) =
                    if let (Some(rows), Some(snapshot)) = (&mut audit_rows, &mut audit_snapshot) {
                        let Some(locations) = crate::auditd::read_group(
                            snapshot,
                            &mut audit_cursor,
                            &mut buffer,
                            rows,
                            &mut next_audit_position,
                            cancelled,
                        )?
                        else {
                            break;
                        };
                        (
                            locations[0].line_number,
                            locations[0].byte_offset,
                            Some(locations),
                        )
                    } else {
                        crate::records::read_record(
                            &mut reader,
                            mode,
                            &mut buffer,
                            &mut pending,
                            cancelled,
                        )?;
                        if buffer.is_empty() {
                            break;
                        }
                        let first_line = lines + 1;
                        lines += crate::records::physical_lines(&buffer);
                        hash.update(&buffer);
                        (first_line, bytes_read, None)
                    };
                events += 1;
                let display_bytes = buffer.strip_suffix(b"\n").unwrap_or(&buffer);
                let display_bytes = display_bytes.strip_suffix(b"\r").unwrap_or(display_bytes);
                let message = String::from_utf8_lossy(display_bytes);
                let mut fields = match (audit_locations, &compiled) {
                    (Some(locations), _) => crate::auditd::fields(&buffer, locations),
                    (None, Some(profile)) => profile.parse(&message),
                    (None, None) => parse_line(&message, mode),
                };
                if std::str::from_utf8(display_bytes).is_err() {
                    let warning = "Invalid UTF-8; display uses replacement characters. Original bytes are preserved.";
                    fields.parse_error = Some(match fields.parse_error {
                        Some(error) => format!("{error} {warning}"),
                        None => warning.into(),
                    });
                }
                parsed += u64::from(fields.parse_status == ParseStatus::Parsed);
                partial += u64::from(fields.parse_status == ParseStatus::Partial);
                unparsed += u64::from(fields.parse_status == ParseStatus::Unparsed);
                text += u64::from(fields.parser == "text");
                warnings += u64::from(fields.parse_error.is_some());
                let json_fields = fields
                    .json_fields
                    .as_ref()
                    .map(|object| serde_json::Value::Object(object.clone()).to_string());
                has_attributes |=
                    index_attributes(&mut attributes, first_id + events as i64, &fields)?;
                appender.append_row(params![
                    first_id + events as i64,
                    first_line as i64,
                    byte_offset as i64,
                    buffer.as_slice(),
                    message.as_ref(),
                    fields.parser,
                    fields.timestamp,
                    fields.timestamp_ms,
                    fields.source_ip,
                    fields.method,
                    fields.path,
                    fields.protocol,
                    fields.status,
                    fields.response_bytes,
                    fields.referrer,
                    fields.user_agent,
                    fields.parse_error,
                    fields.parse_status.as_str(),
                    source_id,
                    json_fields,
                ])?;
                if !auditd {
                    bytes_read += buffer.len() as u64;
                }
                if resumable && events.is_multiple_of(crate::CHECKPOINT_EVENTS) {
                    appender.flush()?;
                    drop(appender);
                    attributes.flush()?;
                    drop(attributes);
                    let state = checkpoint.as_mut().ok_or(EngineError::InvalidCheckpoint)?;
                    state.bytes_read = bytes_read;
                    state.lines = lines;
                    state.events = events;
                    state.parsed = parsed;
                    state.partial = partial;
                    state.unparsed = unparsed;
                    state.text = text;
                    state.warnings = warnings;
                    self.write_checkpoint(state)?;
                    self.connection()?
                        .execute_batch("COMMIT; BEGIN TRANSACTION;")?;
                    appender = self.connection()?.appender(events_table)?;
                    attributes = self.connection()?.appender(attributes_table)?;
                    progress(ImportProgress {
                        bytes_read,
                        total_bytes,
                        lines_read: lines,
                        records_read: None,
                        elapsed_ms: started.elapsed().as_millis() as u64,
                    });
                }
                if last_progress.elapsed() >= Duration::from_millis(100) {
                    progress(ImportProgress {
                        bytes_read,
                        total_bytes,
                        lines_read: lines,
                        records_read: None,
                        elapsed_ms: started.elapsed().as_millis() as u64,
                    });
                    last_progress = Instant::now();
                }
            }
            appender.flush()?;
            drop(appender);
            attributes.flush()?;
            drop(attributes);
            drop(audit_rows);
            drop(audit_statement);
            if auditd {
                connection.execute_batch("DROP TABLE audit_records;")?;
                reader.seek(SeekFrom::Start(0))?;
                if crate::compression::digest_reader(&mut reader, cancelled)?
                    != format!("{:x}", hash.clone().finalize())
                {
                    return Err(EngineError::SourceChanged);
                }
            }
            if cancelled.load(Ordering::Relaxed) {
                return Err(EngineError::Cancelled);
            }
            let after = reader.get_ref().metadata()?;
            if bytes_read != total_bytes || after.len() != total_bytes {
                return Err(EngineError::SourceChanged);
            }
            let original_after = std::fs::metadata(original_path)?;
            if original_metadata.len() != original_after.len()
                || original_metadata.modified().ok() != original_after.modified().ok()
            {
                return Err(EngineError::SourceChanged);
            }
            let expected_original = compression
                .as_ref()
                .map(|info| &info.compressed_sha256)
                .or(full_hash.as_ref());
            if let Some(expected) = expected_original {
                if crate::compression::digest(original_path, cancelled)? != *expected {
                    return Err(EngineError::SourceChanged);
                }
            }
            let summary = SourceSummary {
                id: source_id as u64,
                provenance: identity
                    .map(|(_, provenance)| provenance.to_string())
                    .unwrap_or_else(|| path.to_string_lossy().into_owned()),
                parser_mode: mode,
                profile: profile.clone(),
                compression: compression.clone(),
                partial_events: partial,
                unparsed_events: unparsed,
                name: identity
                    .map(|(name, _)| name.to_string())
                    .unwrap_or_else(|| {
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    }),
                total_bytes,
                total_events: events,
                total_lines: lines,
                parsed_events: parsed,
                text_events: text,
                warning_events: warnings,
                sha256: full_hash
                    .clone()
                    .unwrap_or_else(|| format!("{:x}", hash.finalize())),
                elapsed_ms: started.elapsed().as_millis() as u64,
            };
            let serialized =
                serde_json::to_string(&summary).map_err(|_| EngineError::UnsupportedCase)?;
            self.connection()?.execute(
                "INSERT INTO sources VALUES (?, ?)",
                params![source_id, serialized],
            )?;
            if resumable {
                self.connection()?.execute_batch("INSERT INTO events SELECT * FROM ingestion_events; INSERT INTO event_attributes SELECT * FROM ingestion_attributes; DROP TABLE ingestion_events; DROP TABLE ingestion_attributes; DROP TABLE ingestion_checkpoint;")?;
            }
            self.connection()?.execute_batch("COMMIT;")?;
            Ok(summary)
        })();
        let summary = match result {
            Ok(summary) => summary,
            Err(error) => {
                self.connection()?.execute_batch("ROLLBACK;")?;
                return Err(if resumable && matches!(error, EngineError::Cancelled) {
                    EngineError::ImportPaused
                } else {
                    error
                });
            }
        };
        if resumable {
            has_attributes = self.connection()?.query_row(
                "SELECT EXISTS(SELECT 1 FROM event_attributes LIMIT 1)",
                [],
                |r| r.get(0),
            )?;
        }
        self.has_json_attributes |= has_attributes;
        self.statistics_cache.borrow_mut().clear();
        self.page_cache.borrow_mut().clear();
        progress(ImportProgress {
            bytes_read,
            total_bytes,
            lines_read: lines,
            records_read: None,
            elapsed_ms: started.elapsed().as_millis() as u64,
        });
        Ok(summary)
    }

    pub fn query(&self, query: &Query) -> Result<QueryPage, EngineError> {
        let started = Instant::now();
        let (predicate, values) = query.predicate_with_json(self.has_json_attributes)?;
        let key = serde_json::to_string(query).map_err(|_| EngineError::InvalidQuery)?;
        if let Some(mut page) = self
            .page_cache
            .borrow()
            .iter()
            .find(|(k, _)| k == &key)
            .map(|(_, p)| p.clone())
        {
            page.elapsed_ms = started.elapsed().as_millis() as u64;
            return Ok(page);
        }
        let cached = self
            .statistics_cache
            .borrow()
            .iter()
            .find(|(p, v, _)| p == &predicate && v == &values)
            .map(|(_, _, s)| s.clone());
        let statistics = match cached {
            Some(stats) => stats,
            None => {
                let stats = statistics(self.connection()?, &predicate, &values)?;
                let mut cache = self.statistics_cache.borrow_mut();
                if cache.len() == 4 {
                    cache.pop_front();
                }
                cache.push_back((predicate.clone(), values.clone(), stats.clone()));
                stats
            }
        };
        let total = statistics.total;
        let rows = if query.offset >= total {
            Vec::new()
        } else if query.is_original_order() {
            let mut statement = self.connection()?.prepare(&format!(
                "SELECT {LIST_COLUMNS} FROM events WHERE id > ? ORDER BY id LIMIT ?"
            ))?;
            statement
                .query_map(params![query.offset as i64, query.limit], event_list_row)?
                .collect::<Result<Vec<_>, _>>()?
        } else {
            // Start at the nearer end so DuckDB need not retain a large skipped prefix.
            // Invert the complete order, including NULLs and the ID tie-breaker.
            let remaining = total - query.offset;
            let limit = remaining.min(u64::from(query.limit));
            let tail = remaining - limit;
            let reverse = tail < query.offset;
            let offset = if reverse { tail } else { query.offset };
            let direction = if query.descending != reverse {
                "DESC"
            } else {
                "ASC"
            };
            let tie = if reverse {
                "FIRST, id DESC"
            } else {
                "LAST, id ASC"
            };
            let mut page_values = Vec::new();
            // Keep the usual prefix when it already contains the full hit.
            // Fetch only a small window for matches farther into the evidence.
            let columns = if !query.search.is_empty()
                && matches!(
                    query.search_field,
                    crate::SearchField::All | crate::SearchField::Raw
                ) {
                const CONTEXT: usize = 16;
                let length = query.search.chars().count();
                let width = 240.max(length + CONTEXT);
                let last_visible_start = (CONTEXT + 1).max(241usize.saturating_sub(length));
                page_values.extend([
                    Value::Text(query.search.clone()),
                    Value::Text(query.search.clone()),
                ]);
                LIST_COLUMNS.replacen(
                    "substring(message, 1, 240)",
                    &format!("CASE WHEN strpos(lower(message), lower(?)) > {last_visible_start}
                         THEN '…' || substring(message, strpos(lower(message), lower(?)) - {CONTEXT}, {width})
                         ELSE substring(message, 1, {width}) END"),
                    1,
                )
            } else {
                LIST_COLUMNS.to_string()
            };
            let mut statement = self.connection()?.prepare(&format!(
                "SELECT {columns} FROM events WHERE {predicate} ORDER BY {} {direction} NULLS {tie} LIMIT ? OFFSET ?",
                query.sort_by.sql()
            ))?;
            page_values.extend(values);
            page_values.push(Value::BigInt(limit as i64));
            page_values.push(Value::BigInt(offset as i64));
            let mut rows = statement
                .query_map(params_from_iter(page_values.iter()), event_list_row)?
                .collect::<Result<Vec<_>, _>>()?;
            if reverse {
                rows.reverse();
            }
            rows
        };
        let page = QueryPage {
            statistics,
            rows,
            total,
            offset: query.offset,
            limit: query.limit,
            elapsed_ms: started.elapsed().as_millis() as u64,
        };
        let mut cache = self.page_cache.borrow_mut();
        if cache.len() == 4 {
            cache.pop_front();
        }
        cache.push_back((key, page.clone()));
        Ok(page)
    }

    pub fn detail(&self, id: u64) -> Result<EventDetail, EngineError> {
        if id > i64::MAX as u64 {
            return Err(EngineError::EventNotFound);
        }
        let mut statement = self.connection()?.prepare(
            "SELECT id, line_number, byte_offset, substring(message, 1, 240), parser,
                    timestamp, timestamp_ms, source_ip, method, path, protocol, status,
                    response_bytes, referrer, user_agent, parse_error, parse_status, source_id, json_fields, message, raw
             FROM events WHERE id = ?",
        )?;
        let mut rows = statement.query(params![id as i64])?;
        let row = rows.next()?.ok_or(EngineError::EventNotFound)?;
        let raw_bytes: Vec<u8> = row.get(20)?;
        event_detail(row, &raw_bytes)
    }
}

fn validate_case_schema(connection: &Connection) -> Result<String, EngineError> {
    let required: &[(&str, &[(&str, &str)])] = &[
        (
            "case_meta",
            &[("schema_version", "INTEGER"), ("name", "VARCHAR")],
        ),
        ("sources", &[("id", "BIGINT"), ("summary", "VARCHAR")]),
        (
            "event_attributes",
            &[
                ("event_id", "BIGINT"),
                ("key", "VARCHAR"),
                ("value", "VARCHAR"),
            ],
        ),
        (
            "events",
            &[
                ("id", "BIGINT"),
                ("line_number", "BIGINT"),
                ("byte_offset", "BIGINT"),
                ("raw", "BLOB"),
                ("message", "VARCHAR"),
                ("parser", "VARCHAR"),
                ("timestamp", "VARCHAR"),
                ("timestamp_ms", "BIGINT"),
                ("source_ip", "VARCHAR"),
                ("method", "VARCHAR"),
                ("path", "VARCHAR"),
                ("protocol", "VARCHAR"),
                ("status", "INTEGER"),
                ("response_bytes", "BIGINT"),
                ("referrer", "VARCHAR"),
                ("user_agent", "VARCHAR"),
                ("parse_error", "VARCHAR"),
                ("parse_status", "VARCHAR"),
                ("source_id", "BIGINT"),
                ("json_fields", "VARCHAR"),
            ],
        ),
    ];
    let mut statement = connection.prepare(
        "SELECT c.column_name, c.data_type
         FROM information_schema.columns c
         JOIN information_schema.tables t USING (table_catalog, table_schema, table_name)
         WHERE c.table_catalog = current_database() AND c.table_schema = 'main'
           AND c.table_name = ? AND t.table_type = 'BASE TABLE'",
    )?;
    for (table, columns) in required {
        let actual = statement
            .query_map(params![table], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<duckdb::Result<std::collections::HashMap<_, _>>>()?;
        if columns
            .iter()
            .any(|(name, ty)| actual.get(*name).map(String::as_str) != Some(*ty))
        {
            return Err(EngineError::UnsupportedCase);
        }
    }
    let mut statement = connection.prepare("SELECT schema_version, name FROM case_meta LIMIT 2")?;
    let mut rows = statement.query([])?;
    let row = rows.next()?.ok_or(EngineError::UnsupportedCase)?;
    let version = row.get::<_, Option<i32>>(0)?;
    let name = row.get::<_, Option<String>>(1)?;
    if version != Some(1) || rows.next()?.is_some() {
        return Err(EngineError::UnsupportedCase);
    }
    name.ok_or(EngineError::UnsupportedCase)
}

pub(crate) fn event_detail(
    row: &duckdb::Row<'_>,
    raw_bytes: &[u8],
) -> Result<EventDetail, EngineError> {
    let mut event = event_row(row)?;
    let message = row.get(19)?;
    let (raw, decoded_xml) = if event.fields.parser == "evtx" {
        (String::new(), Some(message))
    } else {
        (message, None)
    };
    let raw_lines: Option<Vec<OriginalLine>> = if event.fields.parser == "auditd" {
        let locations = event
            .fields
            .json_fields
            .as_mut()
            .and_then(|attributes| attributes.remove(crate::auditd::LOCATIONS))
            .and_then(|value| serde_json::from_value::<Vec<crate::auditd::Location>>(value).ok())
            .ok_or(EngineError::InvalidAuditProvenance)?;
        if locations
            .first()
            .map(|location| (location.line_number, location.byte_offset))
            != Some((event.line_number, event.byte_offset))
            || event.line_number == 0
        {
            return Err(EngineError::InvalidAuditProvenance);
        }
        let mut lines = raw_bytes.split_inclusive(|&byte| byte == b'\n');
        let mut minimum_offset = event.byte_offset;
        let mut previous_line = 0;
        let mut originals = Vec::new();
        for location in locations {
            let line = lines.next().ok_or(EngineError::InvalidAuditProvenance)?;
            if location.line_number <= previous_line || location.byte_offset < minimum_offset {
                return Err(EngineError::InvalidAuditProvenance);
            }
            minimum_offset = location
                .byte_offset
                .checked_add(line.len() as u64)
                .ok_or(EngineError::InvalidAuditProvenance)?;
            previous_line = location.line_number;
            let line = line.strip_suffix(b"\n").unwrap_or(line);
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            originals.push(OriginalLine {
                line_number: location.line_number,
                byte_offset: location.byte_offset,
                text: String::from_utf8_lossy(line).into_owned(),
            });
        }
        if lines.next().is_some() {
            return Err(EngineError::InvalidAuditProvenance);
        }
        Some(originals)
    } else {
        None
    };
    let end_line_number = raw_lines
        .as_ref()
        .and_then(|lines| lines.last())
        .map_or_else(
            || event.line_number + crate::records::physical_lines(raw_bytes).saturating_sub(1),
            |line| line.line_number,
        );
    Ok(EventDetail {
        end_line_number,
        event,
        raw,
        raw_hex: std::str::from_utf8(raw_bytes)
            .err()
            .map(|_| raw_bytes.iter().map(|byte| format!("{byte:02x}")).collect()),
        decoded_xml,
        raw_lines,
    })
}

fn index_attributes(
    appender: &mut duckdb::Appender<'_>,
    id: i64,
    fields: &ParsedFields,
) -> duckdb::Result<bool> {
    let mut indexed = false;
    for (key, value) in fields.json_fields.iter().flatten() {
        let scalar = match value {
            serde_json::Value::String(value) => std::borrow::Cow::Borrowed(value.as_str()),
            serde_json::Value::Number(_) | serde_json::Value::Bool(_) => value.to_string().into(),
            _ => continue,
        };
        appender.append_row(params![id, key, scalar.as_ref()])?;
        indexed = true;
    }
    Ok(indexed)
}

fn event_list_row(row: &duckdb::Row<'_>) -> duckdb::Result<EventRow> {
    let mut event = event_row(row)?;
    if let Some(fields) = &mut event.fields.json_fields {
        fields.retain(|key, _| key == "evtx.recordId");
    }
    Ok(event)
}

fn event_row(row: &duckdb::Row<'_>) -> duckdb::Result<EventRow> {
    Ok(EventRow {
        source_id: row.get::<_, i64>(17)? as u64,
        id: row.get::<_, i64>(0)? as u64,
        line_number: row.get::<_, i64>(1)? as u64,
        byte_offset: row.get::<_, i64>(2)? as u64,
        preview: row.get(3)?,
        fields: ParsedFields {
            parser: row.get(4)?,
            parse_status: match row.get::<_, String>(16)?.as_str() {
                "parsed" => ParseStatus::Parsed,
                "partial" => ParseStatus::Partial,
                _ => ParseStatus::Unparsed,
            },
            timestamp: row.get(5)?,
            timestamp_ms: row.get(6)?,
            source_ip: row.get(7)?,
            method: row.get(8)?,
            path: row.get(9)?,
            protocol: row.get(10)?,
            status: row.get(11)?,
            response_bytes: row.get(12)?,
            referrer: row.get(13)?,
            user_agent: row.get(14)?,
            parse_error: row.get(15)?,
            json_fields: row
                .get::<_, Option<String>>(18)?
                .and_then(|value| serde_json::from_str(&value).ok()),
        },
    })
}

#[cfg(test)]
mod security_tests {
    use super::*;

    #[test]
    fn case_open_rejects_incompatible_column_types_even_when_empty() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("wrong-schema.dfir");
        let mut engine = Engine::new().unwrap();
        engine.save_case(&path).unwrap();
        engine
            .connection()
            .unwrap()
            .execute_batch(
                "DROP TABLE sources; CREATE TABLE sources (id VARCHAR, summary VARCHAR);",
            )
            .unwrap();
        drop(engine);
        assert!(matches!(
            Engine::open_case(&path),
            Err(EngineError::UnsupportedCase)
        ));
    }

    #[test]
    fn audit_detail_reports_missing_original_line_positions() {
        use std::io::Write;
        let mut input = tempfile::NamedTempFile::new().unwrap();
        input
            .write_all(
                concat!(
                    "type=SYSCALL msg=audit(1760000000.1:7): success=yes\n",
                    "type=EOE msg=audit(1760000000.1:7): \n",
                )
                .as_bytes(),
            )
            .unwrap();
        let mut engine = Engine::new().unwrap();
        engine
            .import(
                input.path(),
                ParserMode::Auditd,
                &AtomicBool::new(false),
                |_| {},
            )
            .unwrap();
        assert_eq!(engine.detail(1).unwrap().raw_lines.unwrap().len(), 2);
        engine
            .connection()
            .unwrap()
            .execute(
                "UPDATE events SET json_fields = ? WHERE id = 1",
                params![serde_json::json!({crate::auditd::LOCATIONS: [
                    {"lineNumber": 1, "byteOffset": 0}
                ]})
                .to_string()],
            )
            .unwrap();
        assert!(matches!(
            engine.detail(1),
            Err(EngineError::InvalidAuditProvenance)
        ));
    }

    #[test]
    fn case_metadata_write_failure_keeps_the_destination_available_for_retry() {
        let mut engine = Engine::new().unwrap();
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("incident.dfir");
        engine.connection().unwrap().execute_batch(
            "DROP TABLE case_meta;
             CREATE TABLE case_meta (schema_version INTEGER, name VARCHAR CHECK (name <> 'incident'));
             INSERT INTO case_meta VALUES (1, 'Temporary case');",
        ).unwrap();

        assert!(engine.save_case(&path).is_err());
        assert!(!path.exists());
        assert!(engine.case_summary().unwrap().path.is_none());

        engine
            .connection()
            .unwrap()
            .execute_batch(
                "DROP TABLE case_meta;
             CREATE TABLE case_meta (schema_version INTEGER, name VARCHAR);
             INSERT INTO case_meta VALUES (1, 'Temporary case');",
            )
            .unwrap();
        assert_eq!(engine.save_case(&path).unwrap().name, "incident");
        drop(engine);
        assert_eq!(
            Engine::open_case(&path)
                .unwrap()
                .case_summary()
                .unwrap()
                .name,
            "incident"
        );
    }

    #[test]
    fn database_disables_external_access_and_extension_downloads() {
        let engine = Engine::new().unwrap();
        for setting in [
            "enable_external_access",
            "autoinstall_known_extensions",
            "autoload_known_extensions",
            "allow_community_extensions",
        ] {
            let enabled: bool = engine
                .connection()
                .unwrap()
                .query_row(&format!("SELECT current_setting('{setting}')"), [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert!(!enabled, "{setting} must be disabled");
        }
        let source = tempfile::NamedTempFile::new().unwrap();
        assert!(engine
            .connection()
            .unwrap()
            .query_row(
                "SELECT content FROM read_text(?)",
                params![source.path().to_str().unwrap()],
                |row| row.get::<_, String>(0)
            )
            .is_err());
        assert!(engine
            .connection()
            .unwrap()
            .execute_batch("SET enable_external_access = true")
            .is_err());
    }
}

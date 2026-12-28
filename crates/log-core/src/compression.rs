//! Gzip decoding is streamed to bounded local scratch storage before parsing.
use crate::EngineError;
use flate2::read::MultiGzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Seek, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

pub const MAX_DECODED_BYTES: u64 = 10 * 1024 * 1024 * 1024;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompressionInfo {
    pub format: String,
    pub compressed_bytes: u64,
    pub compressed_sha256: String,
}

pub(crate) fn digest(path: &Path, cancelled: &AtomicBool) -> Result<String, EngineError> {
    digest_reader(File::open(path)?, cancelled)
}

pub(crate) fn digest_reader(
    reader: impl Read,
    cancelled: &AtomicBool,
) -> Result<String, EngineError> {
    let mut reader = DigestReader::new(reader);
    copy_checked(&mut reader, &mut std::io::sink(), cancelled)?;
    Ok(reader.digest())
}

struct DigestReader<R> {
    input: R,
    hash: Sha256,
    bytes: u64,
}

impl<R: Read> DigestReader<R> {
    fn new(input: R) -> Self {
        Self {
            input,
            hash: Sha256::new(),
            bytes: 0,
        }
    }

    fn digest(self) -> String {
        format!("{:x}", self.hash.finalize())
    }
}

impl<R: Read> Read for DigestReader<R> {
    fn read(&mut self, data: &mut [u8]) -> std::io::Result<usize> {
        let n = self.input.read(data)?;
        self.hash.update(&data[..n]);
        self.bytes += n as u64;
        Ok(n)
    }
}

fn copy_checked(
    mut reader: impl Read,
    mut output: impl Write,
    cancelled: &AtomicBool,
) -> Result<(), EngineError> {
    let mut buffer = [0; 256 * 1024];
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err(EngineError::Cancelled);
        }
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        output.write_all(&buffer[..n])?;
    }
    Ok(())
}

pub(crate) fn snapshot(
    input: impl Read,
    size: u64,
    cancelled: &AtomicBool,
) -> Result<(File, String), EngineError> {
    let mut reader = DigestReader::new(input.take(size.saturating_add(1)));
    let mut snapshot = tempfile::tempfile()?;
    copy_checked(&mut reader, &mut snapshot, cancelled)?;
    if reader.bytes != size {
        return Err(EngineError::SourceChanged);
    }
    snapshot.rewind()?;
    Ok((snapshot, reader.digest()))
}

pub(crate) fn decode(
    input: &mut BufReader<File>,
    size: u64,
    cancelled: &AtomicBool,
    limit: u64,
) -> Result<Option<(File, CompressionInfo)>, EngineError> {
    if !input.fill_buf()?.starts_with(b"\x1f\x8b") {
        return Ok(None);
    }
    let hashing_input = DigestReader::new(input.take(size.saturating_add(1)));
    let mut decoder = MultiGzDecoder::new(hashing_input);
    let mut output = tempfile::tempfile()?;
    let mut buffer = [0; 256 * 1024];
    let mut bytes = 0u64;
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err(EngineError::Cancelled);
        }
        let n = decoder
            .read(&mut buffer)
            .map_err(|_| EngineError::InvalidCompression)?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        if bytes > limit {
            return Err(EngineError::DecompressionLimit);
        }
        output.write_all(&buffer[..n])?;
    }
    let hashing_input = decoder.into_inner();
    if hashing_input.bytes != size {
        return Err(EngineError::SourceChanged);
    }
    output.rewind()?;
    Ok(Some((
        output,
        CompressionInfo {
            format: "gzip".into(),
            compressed_bytes: size,
            compressed_sha256: hashing_input.digest(),
        },
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streaming_limit_accepts_exact_bound_and_rejects_next_byte() {
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        encoder.write_all(b"12345").unwrap();
        let mut input = tempfile::NamedTempFile::new().unwrap();
        input.write_all(&encoder.finish().unwrap()).unwrap();
        let size = input.as_file().metadata().unwrap().len();
        let mut reader = BufReader::new(input.reopen().unwrap());
        assert!(decode(&mut reader, size, &AtomicBool::new(false), 5)
            .unwrap()
            .is_some());
        reader.rewind().unwrap();
        assert!(matches!(
            decode(&mut reader, size, &AtomicBool::new(false), 4),
            Err(EngineError::DecompressionLimit)
        ));
    }
}

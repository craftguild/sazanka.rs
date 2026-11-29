use file_format::FileFormat;
use std::io::{self, Read};

pub const SAMPLE_LIMIT: u64 = 64 * 1024;

/// Identify a listing entry from its name, then a bounded sample of its opened file.
pub fn detect(name: &str, reader: impl Read) -> io::Result<String> {
    if let Some(kind) = mime_guess::from_path(name)
        .first_raw()
        .filter(|kind| *kind != "application/octet-stream")
    {
        return Ok(kind.to_owned());
    }

    let mut bytes = Vec::new();
    reader.take(SAMPLE_LIMIT).read_to_end(&mut bytes)?;
    let sample = match std::str::from_utf8(&bytes) {
        // Sampling can cut a valid UTF-8 character at the boundary.
        Err(error) if bytes.len() == SAMPLE_LIMIT as usize && error.error_len().is_none() => {
            &bytes[..error.valid_up_to()]
        }
        _ => &bytes,
    };
    let format = FileFormat::from_bytes(sample);
    let kind = if format == FileFormat::ArbitraryBinaryData {
        "unrecognized"
    } else {
        format.media_type()
    };
    Ok(kind.to_owned())
}

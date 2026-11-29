use sazanka::file_type::{SAMPLE_LIMIT, detect};
use std::io::{self, Read};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

struct Unreadable;
impl Read for Unreadable {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::ErrorKind::PermissionDenied.into())
    }
}

#[test]
fn a_specific_extension_wins_without_reading_contents() {
    assert_eq!(detect("document.txt", PNG).unwrap(), "text/plain");
    assert_eq!(detect("PHOTO.PNG", Unreadable).unwrap(), "image/png");
}

#[test]
fn unknown_and_generic_extensions_fall_back_to_content_signatures() {
    for name in ["image", "image.unknown-format", "image.bin"] {
        assert_eq!(detect(name, PNG).unwrap(), "image/png");
    }
    assert_eq!(
        detect("document", &b"%PDF-1.7\n"[..]).unwrap(),
        "application/pdf"
    );
}

#[test]
fn text_empty_and_unknown_binary_inputs_have_distinct_results() {
    assert_eq!(
        detect("notes", "日本語のテキスト\n".as_bytes()).unwrap(),
        "text/plain"
    );
    assert_eq!(detect("empty", &b""[..]).unwrap(), "application/x-empty");
    assert_eq!(
        detect("opaque", &[0, 255, 1, 2][..]).unwrap(),
        "unrecognized"
    );
    assert_eq!(
        detect("opaque.bin", &[0; 1024][..]).unwrap(),
        "unrecognized"
    );
}

struct EndlessText {
    bytes_read: u64,
}
impl Read for EndlessText {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        assert!(
            self.bytes_read < SAMPLE_LIMIT,
            "read beyond the sample bound"
        );
        buffer.fill(b'a');
        self.bytes_read += buffer.len() as u64;
        Ok(buffer.len())
    }
}

#[test]
fn inspection_is_bounded_and_preserves_utf8_at_the_sample_edge() {
    let mut source = EndlessText { bytes_read: 0 };
    assert_eq!(detect("long-text", &mut source).unwrap(), "text/plain");
    assert_eq!(source.bytes_read, SAMPLE_LIMIT);
    let text = "日".repeat(SAMPLE_LIMIT as usize);
    assert_eq!(
        detect("long-japanese", text.as_bytes()).unwrap(),
        "text/plain"
    );
}

#[test]
fn read_failures_are_reported_as_io_errors() {
    assert_eq!(
        detect("unknown", Unreadable).unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
}

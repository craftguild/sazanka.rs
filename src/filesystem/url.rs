use axum::http::StatusCode;
use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};

const SEGMENT: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'/')
    .add(b':')
    .add(b';')
    .add(b'<')
    .add(b'=')
    .add(b'>')
    .add(b'?')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

pub fn validate_name(name: &str) -> Result<(), StatusCode> {
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', '\0']) {
        Err(StatusCode::NOT_FOUND)
    } else {
        Ok(())
    }
}

pub fn decode(path: &str) -> Result<Vec<String>, StatusCode> {
    path.split('/')
        .filter(|s| !s.is_empty())
        .map(|part| {
            let bytes = part.as_bytes();
            for (i, byte) in bytes.iter().enumerate() {
                if *byte == b'%'
                    && (i + 2 >= bytes.len()
                        || !bytes[i + 1].is_ascii_hexdigit()
                        || !bytes[i + 2].is_ascii_hexdigit())
                {
                    return Err(StatusCode::BAD_REQUEST);
                }
            }
            let name = percent_decode_str(part)
                .decode_utf8()
                .map_err(|_| StatusCode::BAD_REQUEST)?;
            validate_name(&name)?;
            Ok(name.into_owned())
        })
        .collect()
}

pub fn segment(name: &str) -> String {
    utf8_percent_encode(name, SEGMENT).to_string()
}

pub fn directory(components: &[String]) -> String {
    if components.is_empty() {
        "/".to_owned()
    } else {
        format!(
            "/{}/",
            components
                .iter()
                .map(|s| segment(s))
                .collect::<Vec<_>>()
                .join("/")
        )
    }
}

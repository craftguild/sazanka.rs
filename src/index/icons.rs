/// Only build-owned SVGs may bypass HTML escaping in the directory template.
pub(super) fn for_type(kind: &str) -> &'static str {
    match kind {
        "directory" => include_str!("../../.generated/icons/folder.svg"),
        "unrecognized" => include_str!("../../.generated/icons/file-question-mark.svg"),
        kind if kind.starts_with("image/") => {
            include_str!("../../.generated/icons/file-image.svg")
        }
        kind if kind.starts_with("audio/") => {
            include_str!("../../.generated/icons/file-music.svg")
        }
        kind if kind.starts_with("video/") => {
            include_str!("../../.generated/icons/file-video-camera.svg")
        }
        "application/zip"
        | "application/gzip"
        | "application/x-gzip"
        | "application/x-tar"
        | "application/x-7z-compressed"
        | "application/vnd.rar"
        | "application/x-rar-compressed"
        | "application/x-bzip"
        | "application/x-bzip2"
        | "application/x-xz"
        | "application/zstd" => include_str!("../../.generated/icons/file-archive.svg"),
        "application/json" | "text/json" => {
            include_str!("../../.generated/icons/file-braces.svg")
        }
        kind if kind.ends_with("+json") => {
            include_str!("../../.generated/icons/file-braces.svg")
        }
        "application/toml" | "application/yaml" | "application/x-yaml" | "text/yaml"
        | "text/x-yaml" | "text/x-toml" => include_str!("../../.generated/icons/file-cog.svg"),
        "text/csv"
        | "text/tab-separated-values"
        | "application/vnd.ms-excel"
        | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
        | "application/vnd.oasis.opendocument.spreadsheet" => {
            include_str!("../../.generated/icons/file-spreadsheet.svg")
        }
        "application/vnd.ms-powerpoint"
        | "application/vnd.openxmlformats-officedocument.presentationml.presentation"
        | "application/vnd.oasis.opendocument.presentation" => {
            include_str!("../../.generated/icons/file-chart-column.svg")
        }
        "application/vnd.sqlite3" | "application/x-sqlite3" | "application/sql" => {
            include_str!("../../.generated/icons/file-database.svg")
        }
        "application/x-sh"
        | "application/x-shellscript"
        | "text/x-shellscript"
        | "application/x-executable"
        | "application/x-elf"
        | "application/vnd.microsoft.portable-executable"
        | "application/x-mach-binary" => {
            include_str!("../../.generated/icons/file-terminal.svg")
        }
        kind if kind.starts_with("font/")
            || kind.starts_with("application/x-font-")
            || kind == "application/vnd.ms-fontobject" =>
        {
            include_str!("../../.generated/icons/file-type-corner.svg")
        }
        "application/javascript"
        | "application/typescript"
        | "application/xml"
        | "application/xhtml+xml"
        | "text/javascript"
        | "text/typescript"
        | "text/html"
        | "text/css"
        | "text/xml"
        | "text/x-rust"
        | "text/x-python"
        | "text/x-c"
        | "text/x-c++"
        | "text/x-java-source" => include_str!("../../.generated/icons/file-code-corner.svg"),
        "application/pdf"
        | "application/rtf"
        | "application/msword"
        | "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        | "application/vnd.oasis.opendocument.text" => {
            include_str!("../../.generated/icons/file-text.svg")
        }
        kind if kind.starts_with("text/") => {
            include_str!("../../.generated/icons/file-text.svg")
        }
        _ => include_str!("../../.generated/icons/file.svg"),
    }
}

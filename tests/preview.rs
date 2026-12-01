mod common;
#[path = "common/media.rs"]
mod media;

use image::GenericImageView;
use std::{fs, os::unix::fs::symlink};

const QUERY: &str = "?sazanka-preview=1";

#[tokio::test]
async fn supported_raster_formats_produce_real_png_thumbnails() {
    let root = tempfile::tempdir().unwrap();
    let source = image::load_from_memory(&media::png(640, 480, [255, 0, 0])).unwrap();
    for (extension, format) in [
        ("jpg", image::ImageFormat::Jpeg),
        ("gif", image::ImageFormat::Gif),
        ("webp", image::ImageFormat::WebP),
    ] {
        let mut bytes = std::io::Cursor::new(Vec::new());
        source.write_to(&mut bytes, format).unwrap();
        fs::write(
            root.path().join(format!("picture.{extension}")),
            bytes.into_inner(),
        )
        .unwrap();
    }
    let server = common::Server::start(root.path(), &["--enable-index"]);
    for extension in ["jpg", "gif", "webp"] {
        let response = reqwest::get(server.url(&format!("/picture.{extension}{QUERY}")))
            .await
            .unwrap();
        assert_eq!(response.status(), 200, "{extension}");
        let image = image::load_from_memory(&response.bytes().await.unwrap()).unwrap();
        assert_eq!(image.dimensions(), (320, 240));
        assert!(image.get_pixel(10, 10)[0] > 200);
    }
}

#[tokio::test]
async fn actual_image_preview_is_uncached_logged_and_preserves_the_file_response() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("picture.png");
    let mut original = media::png(640, 480, [255, 0, 0]);
    let mut replacement = media::png(640, 480, [0, 0, 255]);
    let size = original.len().max(replacement.len());
    original.resize(size, 0);
    replacement.resize(size, 0);
    fs::write(&path, &original).unwrap();
    let same_time = fs::metadata(&path).unwrap().modified().unwrap();
    let server = common::Server::start(root.path(), &["--enable-index"]);
    let client = reqwest::Client::new();
    assert_eq!(
        client
            .get(server.url("/picture.png?ordinary=1"))
            .send()
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap(),
        original
    );
    let _ = server.record();
    let response = client
        .get(server.url(&format!("/picture.png{QUERY}")))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["content-type"], "image/png");
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(response.headers()["x-content-type-options"], "nosniff");
    let length = response.content_length().unwrap();
    let bytes = response.bytes().await.unwrap();
    let decoded = image::load_from_memory(&bytes).unwrap();
    assert_eq!(decoded.dimensions(), (320, 240));
    assert!(decoded.get_pixel(10, 10)[0] > 240);
    let record = server.record();
    assert!(record.to_string().contains("sazanka-preview=1"));
    assert!(record.to_string().contains(&length.to_string()));
    let head = client
        .head(server.url(&format!("/picture.png{QUERY}")))
        .send()
        .await
        .unwrap();
    assert_eq!(head.status(), 200);
    assert_eq!(
        head.headers()["content-length"]
            .to_str()
            .unwrap()
            .parse::<u64>()
            .unwrap(),
        length
    );
    assert!(head.bytes().await.unwrap().is_empty());
    let _ = server.record();
    fs::write(&path, replacement).unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(same_time)
        .unwrap();
    let bytes = client
        .get(server.url(&format!("/picture.png{QUERY}")))
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    let decoded = image::load_from_memory(&bytes).unwrap();
    assert!(
        decoded.get_pixel(10, 10)[2] > 240,
        "Regeneration must reflect the current opened file"
    );
}

#[tokio::test]
async fn pdf_preview_selects_first_page_with_embedded_font_fallback_offline() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("document.pdf"), media::pdf()).unwrap();
    let server = common::Server::start(root.path(), &["--enable-index"]);
    let response = reqwest::get(server.url(&format!("/document.pdf{QUERY}")))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let image = image::load_from_memory(&response.bytes().await.unwrap()).unwrap();
    assert_eq!(image.dimensions(), (160, 100));
    let pixel = image.get_pixel(5, 5);
    assert!(
        pixel[0] > 200 && pixel[2] < 100,
        "Only the red first page is rendered"
    );
    assert!(
        image
            .to_rgb8()
            .pixels()
            .any(|pixel| pixel.0.iter().all(|c| *c < 30)),
        "Fallback-font text must be visible"
    );
    use tokio::io::AsyncWriteExt;
    let mut child = tokio::process::Command::new(common::binary())
        .args(["__sazanka_preview", "pdf"])
        .env("PATH", "")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(&media::pdf()).await.unwrap();
    drop(stdin);
    let output = tokio::time::timeout(std::time::Duration::from_secs(3), child.wait_with_output())
        .await
        .unwrap()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        image::load_from_memory(&output.stdout)
            .unwrap()
            .dimensions(),
        (160, 100)
    );
}

#[tokio::test]
async fn preview_keeps_publication_method_and_enable_index_boundaries() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let png = media::png(20, 12, [255, 0, 0]);
    fs::write(root.path().join("visible.png"), &png).unwrap();
    fs::write(root.path().join(".hidden.png"), &png).unwrap();
    fs::write(outside.path().join("outside.png"), &png).unwrap();
    symlink(
        outside.path().join("outside.png"),
        root.path().join("linked.png"),
    )
    .unwrap();
    let server = common::Server::start(root.path(), &["--enable-index"]);
    let client = reqwest::Client::new();
    for path in [
        "/",
        "/missing.png",
        "/.hidden.png",
        "/linked.png",
        "/%2e%2e/outside.png",
    ] {
        assert_eq!(
            client
                .get(server.url(&format!("{path}{QUERY}")))
                .send()
                .await
                .unwrap()
                .status(),
            404,
            "{path}"
        );
    }
    let response = client
        .post(server.url(&format!("/visible.png{QUERY}")))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 405);
    assert_eq!(response.headers()["allow"], "GET, HEAD");
    let disabled = common::Server::start(root.path(), &[]);
    assert_eq!(
        client
            .get(disabled.url(&format!("/visible.png{QUERY}")))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    assert_eq!(
        client
            .get(disabled.url("/visible.png"))
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
}

#[tokio::test]
async fn invalid_unsupported_and_oversized_inputs_fail_without_breaking_static_serving() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("invalid.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    fs::write(root.path().join("invalid.pdf"), b"%PDF-1.4\ninvalid").unwrap();
    fs::write(root.path().join("text.txt"), "text").unwrap();
    fs::File::create(root.path().join("huge.png"))
        .unwrap()
        .set_len(sazanka::preview::MAX_INPUT + 1)
        .unwrap();
    let server = common::Server::start(root.path(), &["--enable-index"]);
    for (path, status) in [
        ("invalid.png", 422),
        ("invalid.pdf", 422),
        ("text.txt", 415),
        ("huge.png", 413),
    ] {
        let response = reqwest::get(server.url(&format!("/{path}{QUERY}")))
            .await
            .unwrap();
        assert_eq!(response.status(), status, "{path}");
    }
    assert_eq!(
        reqwest::get(server.url("/text.txt"))
            .await
            .unwrap()
            .text()
            .await
            .unwrap(),
        "text"
    );
}

#[tokio::test]
async fn oversized_decoded_dimensions_are_rejected_before_full_decode() {
    let root = tempfile::tempdir().unwrap();
    let mut png = media::png(20, 12, [255, 0, 0]);
    png[16..20].copy_from_slice(&10_000_u32.to_be_bytes());
    png[20..24].copy_from_slice(&10_000_u32.to_be_bytes());
    let mut crc = !0_u32;
    for byte in &png[12..29] {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320_u32 & 0_u32.wrapping_sub(crc & 1));
        }
    }
    png[29..33].copy_from_slice(&(!crc).to_be_bytes());
    fs::write(root.path().join("pixels.png"), png).unwrap();
    let server = common::Server::start(root.path(), &["--enable-index"]);
    assert_eq!(
        reqwest::get(server.url(&format!("/pixels.png{QUERY}")))
            .await
            .unwrap()
            .status(),
        413
    );
}

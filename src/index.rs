use crate::{
    file_type,
    filesystem::{Node, SafeRoot, is_unavailable, url},
};
use askama::Template;
use base64::{Engine, engine::general_purpose::STANDARD};
use cap_std::fs::Dir;
use sha2::{Digest, Sha256};
use std::io;
use time::OffsetDateTime;

mod icons;

const CSS: &str = include_str!("../.generated/index.css");
const JS: &str = include_str!("../.generated/index.js");

pub struct Entry {
    name: String,
    href: String,
    directory: bool,
    icon: &'static str,
    preview: bool,
    bytes: u64,
    size: String,
    modified: i128,
    time: String,
    datetime: Option<String>,
}

struct Breadcrumb {
    name: String,
    href: String,
}

#[derive(Template)]
#[template(path = "index.html")]
struct Index {
    path: String,
    breadcrumbs: Vec<Breadcrumb>,
    parent: Option<String>,
    entries: Vec<Entry>,
    css: &'static str,
    js: &'static str,
    icons: Icons,
}

struct Icons {
    neutral: &'static str,
    home: &'static str,
    up: &'static str,
    down: &'static str,
    parent: &'static str,
    chevron: &'static str,
    preview: &'static str,
    close: &'static str,
}

const ICONS: Icons = Icons {
    neutral: include_str!("../.generated/icons/chevrons-up-down.svg"),
    home: include_str!("../.generated/icons/house.svg"),
    up: include_str!("../.generated/icons/chevron-up.svg"),
    down: include_str!("../.generated/icons/chevron-down.svg"),
    parent: include_str!("../.generated/icons/arrow-up-left.svg"),
    chevron: include_str!("../.generated/icons/chevron-right.svg"),
    preview: include_str!("../.generated/icons/search.svg"),
    close: include_str!("../.generated/icons/x.svg"),
};

pub fn render(dir: Dir, components: &[String]) -> io::Result<String> {
    let mut entries = Vec::new();
    for entry in dir.entries()? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if url::validate_name(&name).is_err() {
            continue;
        }
        let (directory, metadata, kind) = match SafeRoot::child(&dir, &name) {
            Ok(Node::File(mut file)) => {
                let metadata = file.metadata()?;
                (false, metadata, file_type::detect(&name, &mut file)?)
            }
            Ok(Node::Directory(dir)) => (
                true,
                dir.into_std_file().metadata()?,
                "directory".to_owned(),
            ),
            Err(error) if is_unavailable(&error) => continue,
            Err(error) => return Err(error),
        };
        let modified = metadata.modified().ok().map(OffsetDateTime::from);
        let bytes = metadata.len();
        entries.push(Entry {
            href: format!(
                "{}{}{}",
                url::directory(components),
                url::segment(&name),
                if directory { "/" } else { "" }
            ),
            icon: icons::for_type(&kind),
            preview: !directory && crate::preview::eligible(&kind, bytes),
            name,
            directory,
            bytes,
            size: if directory {
                "—".to_owned()
            } else {
                size(bytes)
            },
            modified: modified.map_or(0, |time| time.unix_timestamp_nanos()),
            datetime: modified.and_then(|time| {
                time.format(&time::format_description::well_known::Rfc3339)
                    .ok()
            }),
            time: modified
                .and_then(|time| {
                    time.format(
                        &time::format_description::parse_borrowed::<2>(
                            "[year]-[month]-[day] [hour]:[minute] UTC",
                        )
                        .expect("format"),
                    )
                    .ok()
                })
                .unwrap_or_else(|| "Unknown".into()),
        });
    }
    entries.sort_by(|a, b| {
        b.directory
            .cmp(&a.directory)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
    let breadcrumbs = std::iter::once(Breadcrumb {
        name: "Home".into(),
        href: "/".into(),
    })
    .chain(components.iter().enumerate().map(|(i, name)| Breadcrumb {
        name: name.clone(),
        href: url::directory(&components[..=i]),
    }))
    .collect();
    Index {
        path: format!("/{}", components.join("/")),
        breadcrumbs,
        parent: (!components.is_empty())
            .then(|| url::directory(&components[..components.len() - 1])),
        entries,
        css: CSS,
        js: JS,
        icons: ICONS,
    }
    .render()
    .map_err(io::Error::other)
}

fn size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let units = ["KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64 / 1024.0;
    let mut unit = units[0];
    for next in &units[1..] {
        if value < 1024.0 {
            break;
        }
        value /= 1024.0;
        unit = next;
    }
    format!("{value:.1} {unit}")
}

pub fn csp() -> String {
    let hash = |text: &str| STANDARD.encode(Sha256::digest(text.as_bytes()));
    format!(
        "default-src 'none'; font-src data:; connect-src 'self'; img-src blob:; script-src 'sha256-{}'; style-src 'sha256-{}'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        hash(JS),
        hash(CSS)
    )
}

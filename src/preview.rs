use std::{
    io::{Read, Write},
    process::ExitCode,
};

mod raster;
mod supervisor;
pub use supervisor::Generator;

pub const QUERY: &str = "sazanka-preview=1";
pub const MAX_INPUT: u64 = 32 * 1024 * 1024;
pub const MAX_OUTPUT: u64 = 512 * 1024;
pub const SIDE: u32 = 320;
const MAX_PIXELS: u64 = 25_000_000;
const WORKER: &str = "__sazanka_preview";

#[derive(Clone, Copy)]
pub enum Kind {
    Image,
    Pdf,
}

pub fn kind(mime: &str) -> Option<Kind> {
    match mime {
        "image/jpeg" | "image/png" | "image/gif" | "image/webp" => Some(Kind::Image),
        "application/pdf" => Some(Kind::Pdf),
        _ => None,
    }
}

pub fn eligible(mime: &str, bytes: u64) -> bool {
    kind(mime).is_some() && bytes > 0 && bytes <= MAX_INPUT
}

#[derive(Debug)]
enum Failure {
    Unsupported,
    Large,
    Invalid,
}

type Result<T> = std::result::Result<T, Failure>;

/// Private stdin/PNG-stdout protocol; it opens no listener or request-supplied path.
pub fn worker_main() -> Option<ExitCode> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_none_or(|arg| arg != WORKER) {
        return None;
    }
    let result = (|| {
        let kind = match args.get(1).and_then(|arg| arg.to_str()) {
            Some("image") if args.len() == 2 => Kind::Image,
            Some("pdf") if args.len() == 2 => Kind::Pdf,
            _ => return Err(Failure::Unsupported),
        };
        let mut input = Vec::new();
        std::io::stdin()
            .take(MAX_INPUT + 1)
            .read_to_end(&mut input)
            .map_err(|_| Failure::Invalid)?;
        if input.len() as u64 > MAX_INPUT {
            return Err(Failure::Large);
        }
        let output = match kind {
            Kind::Image => raster::image(&input)?,
            Kind::Pdf => raster::pdf(input)?,
        };
        if output.len() as u64 > MAX_OUTPUT {
            return Err(Failure::Large);
        }
        std::io::stdout()
            .write_all(&output)
            .map_err(|_| Failure::Invalid)
    })();
    Some(ExitCode::from(match result {
        Ok(()) => 0,
        Err(Failure::Unsupported) => 2,
        Err(Failure::Large) => 3,
        Err(Failure::Invalid) => 4,
    }))
}

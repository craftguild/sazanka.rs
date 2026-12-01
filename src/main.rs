include!(concat!(env!("OUT_DIR"), "/craftguild.rs"));

fn main() -> std::process::ExitCode {
    if let Some(code) = sazanka::preview::worker_main() {
        return code;
    }
    sazanka::cli::main(BUILD_INFO, SBOM)
}

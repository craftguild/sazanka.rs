include!(concat!(env!("OUT_DIR"), "/craftguild.rs"));

fn main() -> std::process::ExitCode {
    sazanka::cli::main(BUILD_INFO, SBOM)
}

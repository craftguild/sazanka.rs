use clap::{CommandFactory, Parser, Subcommand};
use craftguild_cli::{Brand, BuildInfo};
use ipnet::IpNet;
use std::{io, path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(
    name = "sazanka",
    about = "Serve a directory of static files",
    disable_version_flag = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serve static files in the foreground
    Serve(Serve),
    /// Print the embedded CycloneDX SBOM
    Sbom,
}

#[derive(clap::Args, Clone)]
pub struct Serve {
    #[arg(long)]
    pub document_root: PathBuf,
    #[arg(long)]
    pub enable_index: bool,
    #[arg(long, default_value = "localhost")]
    pub bind_host: String,
    #[arg(long, default_value_t = 8080)]
    pub bind_port: u16,
    #[arg(long)]
    pub trusted_proxy: Vec<IpNet>,
    #[arg(long)]
    pub json: bool,
}

pub fn main(info: BuildInfo<'_>, sbom: &[u8]) -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let brand = Brand {
        banner: include_str!("../assets/banner.txt"),
        project: "sazanka.rs",
    };
    let presentation =
        if args.is_empty() || (args.len() == 1 && (args[0] == "--help" || args[0] == "-h")) {
            Some(craftguild_cli::help(
                &mut io::stdout(),
                brand,
                &Cli::command().render_long_help().to_string(),
            ))
        } else if args.len() == 1 && (args[0] == "--version" || args[0] == "-V") {
            Some(craftguild_cli::version(&mut io::stdout(), brand, info))
        } else {
            None
        };
    if let Some(result) = presentation {
        return if result.is_ok() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    let cli = Cli::parse();
    match cli.command {
        Command::Sbom => {
            if craftguild_cli::sbom(&mut io::stdout(), sbom).is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Command::Serve(options) => {
            match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => {
                    let success = runtime.block_on(crate::runtime::serve(options));
                    // A canceled filesystem operation must not extend process shutdown.
                    runtime.shutdown_timeout(std::time::Duration::ZERO);
                    if success {
                        ExitCode::SUCCESS
                    } else {
                        ExitCode::FAILURE
                    }
                }
                Err(error) => {
                    eprintln!("sazanka: runtime startup failed: {error}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}

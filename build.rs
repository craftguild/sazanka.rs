fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    craftguild_cli_build::emit(std::path::Path::new(env!("CARGO_MANIFEST_DIR")), "sazanka")?;
    for asset in [".generated/index.css", ".generated/index.js"] {
        println!("cargo:rerun-if-changed={asset}");
        assert!(
            std::fs::metadata(asset)?.is_file(),
            "Run npm run build first"
        );
    }
    Ok(())
}

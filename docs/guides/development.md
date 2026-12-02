# Development

The repository contains one Rust package, an internal library and the `sazanka` binary.
Rust owns CLI, filesystem, HTTP, logging and artifact acceptance.
JavaScript and Playwright own directory-index interaction and browser acceptance.
The lifecycle is transient; its design and stderr phase history require no database or persistent business aggregate.

Run `make setup` explicitly to restore the pinned engine, fetch locked Cargo dependencies, install locked npm dependencies with package lifecycle scripts disabled and prepare Chromium.
Rust 1.95.0, its rustfmt/Clippy components, Node.js 24, Python 3 and tokei 15.0.0 must already be available.
On a minimal Linux host, install the Playwright browser's OS prerequisites during host setup.
No setup step installs a global sazanka binary or changes an existing service.

`make build` compiles a release artifact through the pinned CraftGuild engine.
Its asset hook runs `npm run build` before sealing.
Tailwind CSS 4.3.5 compiles the Askama template's classes; fixed JavaScript, selected Lucide SVGs and Regular and Medium IBM Plex Mono and IBM Plex Sans JP WOFF2 faces are copied into ignored `.generated/` outputs.
Full third-party notices are retained in the embedded stylesheet, and supplemental SBOM records identify shipped CSS, icons and fonts.
Build scripts verify prepared inputs and embed identity/SBOM; they perform no dependency installation or nested Cargo operations.
The index script combines sorting, table-layout and preview modules, and its fixed Lucide selection includes search and close icons for eligible media previews.
The table-layout module synchronizes the fixed action table with metadata row order and geometry after sorting, font loading and viewport changes.
Hayro and Rust image decoders generate previews in an internal mode of the same executable; their embedded PDF font/profile notices are retained in the stylesheet and supplemental SBOM.
Small original PNG/PDF fixtures in tests/fixtures are shared by native and browser acceptance; tests/common/media.rs defines their construction.

`make check` builds, runs Rust tests and Playwright tests, formats/lints/type-checks the applicable languages, checks source roles and measures implementation Code with tokei 15.0.0.
Tests and helpers have explicit roles and do not receive implementation size limits.
All implementation files should remain cohesive and at most 400 Code lines.
Use `make prepare` after source changes before focused `cargo test --locked --release --test NAME` or `cargo clippy --locked --release --all-targets -- -D warnings`.
Cargo operations sharing a target directory run sequentially.

`make acceptance ACCEPTANCE_ARGS='--gate artifact'` exercises the actual engine-produced release executable and its embedded SBOM/assets.
`make acceptance PROFILE=debug ACCEPTANCE_ARGS='--gate artifact'` selects a debug artifact independently.
Native CI qualifies macOS Apple silicon and Linux x86_64 GNU separately.
Release packaging verifies clean-source identity, full commit, target/profile, sidecar SBOM equality and receipt-backed hashes.
Public installer tests use anonymous downloads and temporary destinations, leaving installed commands and services untouched.

Task status and private verification evidence live only in local Beads and ignored evidence directories.
Neither belongs in source exports or release assets.

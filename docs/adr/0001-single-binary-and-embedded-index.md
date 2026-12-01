# ADR-001: One foreground binary with embedded index assets

Status: Accepted.
Date: 2026-11-29.
Acceptance of this decision alone does not establish implementation or platform qualification.

## Context

sazanka.rs needs a small, independently usable static HTTP server for macOS Apple silicon and Linux x86_64.
Directory browsing should be polished while installation and runtime requirements remain small.
The product should follow CraftGuild's common CLI, build-identity, SBOM and distribution contracts.

## Decision

Use one Rust package, one public `sazanka` executable and cohesive internal modules, with testable server code exposed through an internal library.
Run `sazanka serve` in the foreground with explicit CLI configuration, stdout access logs and stderr diagnostics.
Use clap, Axum/Tokio and tower-http, with a safe filesystem backend as specified in [ADR-002](0002-static-routing-and-publication-boundary.md).
Use Askama for HTML rendering and autoescaping, Tailwind CSS 4.3.5 for styling and small vanilla JavaScript for sorting through directory-table column headings.
The owner's 2026-11-29 presentation feedback removes search and separate sort controls; the current design owns this revised view contract.
Compile assets during the canonical build and embed the resulting CSS and JavaScript into generated pages from the executable.
Use embedded IBM Plex Mono fonts with IBM Plex Sans JP for Japanese glyphs and fixed Lucide inline SVG icons; runtime content must not require external assets or reserved asset URL paths.
The index uses a restrained winter-flower rose accent, rounded surfaces, light shadows, accessible controls, mobile layouts and system light/dark preference.
The [design](../design.md) defines the exact index features and generated-page-only CSP.

Pin Rust 1.95.0, minimum Rust 1.95, edition 2024 and standards v0.6.2 at `be63eefb44a850a01f4cc065c66fff2fe558ee18`.
Keep common-crate Git revisions aligned with the engine pin and commit locked Rust/npm inputs.
Node.js 24 and npm are development/build tools; they are not executable runtime dependencies.
Prepare assets before standards sealing, include actual shipped asset/license evidence in the SBOM and keep build scripts limited to verification/embedding.
The intended repository is `craftguild/sazanka.rs`; the first product release is 0.1.0, with registry publication disabled.
The owner's 2026-11-29 publication decision keeps preparation and v0.1.0 Release asset qualification private, then makes the final repository public.
Distribute `aarch64-apple-darwin` and `x86_64-unknown-linux-gnu` binaries with sidecar SBOMs, checksums and a generated public curl installer.

## Consequences

The executable can serve local content without an installed compiler, Node.js, an asset directory or runtime asset downloads.
Asset changes require a rebuild; there is one versioned delivery unit rather than a separately deployed frontend.
The small JavaScript component has its own type/lint/browser checks, while Rust owns server and artifact acceptance.
Embedded Tailwind output, Lucide icons and IBM Plex fonts retain applicable license evidence and count as shipped assets; merely installing a build dependency does not make it a runtime SBOM component.
File streaming and bounded logging are required resource properties; no numeric performance qualification is introduced.
Native artifact and installer acceptance on each target remains a release condition, independent of this accepted design.

ADR-004 extends this decision with uncached media previews and an internal same-executable generator process; the public executable and embedded-asset boundary remain unchanged.

The foreground phases are transient process state, with stderr transition diagnostics and no persistent recovery entity.
As explained in the design's process-lifetime section, a database, durable state-history model and Header-Detail aggregate would not serve the current requirements.

## Alternatives considered

Separate runtime web assets would make installation and URL ownership more complicated for a small embedded index.
A client application framework would add build and maintenance cost beyond the required list interactions.
A multi-crate workspace has no current ownership or reuse need; cohesive modules are sufficient.

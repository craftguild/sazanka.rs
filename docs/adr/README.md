# Architecture decisions

These records describe the accepted design for sazanka.rs as an independent static HTTP server.
Accepted means a design decision; it does not mean the implementation, tests, native platform acceptance or release has been completed.
The [design](../design.md) owns exact interfaces, behavior and acceptance requirements; [AGENTS.md](../../AGENTS.md) owns contributor instructions.
Current task and verification evidence belongs in local Beads rather than this decision index.

| ADR | Decision | Status |
| --- | --- | --- |
| [001](0001-single-binary-and-embedded-index.md) | One foreground Rust binary with embedded directory-index assets and fixed CraftGuild build/distribution rules. | Accepted, 2026-11-29 |
| [002](0002-static-routing-and-publication-boundary.md) | Exact static paths, index-document precedence and capability-based publication without hidden paths or symlink traversal. | Accepted, 2026-11-29 |
| [003](0003-access-logs-and-trusted-proxies.md) | Stdout combined/JSON access records, explicit proxy trust and bounded failure-aware logging. | Accepted, 2026-11-29 |
| [004](0004-uncached-media-previews.md) | Uncached on-demand media thumbnails and pointer-anchored index previews, extending 001 and 002. | Accepted for implementation, 2026-12-01 |

Record a superseding decision when an accepted boundary changes; keep the reason and relationship explicit.
Do not use these records as an implementation checklist or a substitute for current-source qualification.

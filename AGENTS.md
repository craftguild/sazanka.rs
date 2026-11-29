<!-- craftguild:common:start -->
Use Craftguild standards 0.1.0 with the fixed engine in standards/engine.json.
Run `make prime` (or `python3 standards/launcher.py prime`) before adoption.
Read relevant topics with `make prime PRIME_ARGS="--topic NAME"`.
Follow the repo-local craftguild-standardize Skill. Run `make check`.
Update explicitly with `craftguild-standards init [--force]`; follow its dependency revision guidance.
<!-- craftguild:common:end -->

# sazanka.rs contributor instructions

sazanka.rs is an independent CraftGuild static HTTP server with the public command `sazanka`.
Describe its own capabilities, interfaces and requirements; omit companion-product integrations, comparisons and migration narratives.
Library dependencies, build tooling and the optional trusted-proxy header protocol may be named where they explain a requirement.

## Read first

- [Design and acceptance contract](docs/design.md).
- [Architecture decisions](docs/adr/README.md), including all three accepted ADRs before initial implementation.
- The active request and actual filesystem, Git HEAD, index and working changes before resuming work.

Accepted ADRs define the intended implementation; their status alone does not establish implementation, test, platform or release qualification.
Track actual implementation and qualification evidence in local Beads.
The active request determines the completion boundary and authorization for implementation and external operations.

## Shared engineering rules

- Apply `~/.codex/skills/engineering-principles/SKILL.md` for design, implementation, review, documentation and verification planning.
- Apply `~/.agents/skills/code-size/SKILL.md` after implementation or refactoring and before handoff; measure implementation Code with tokei 15.0.0 and target at most 400 per file.
- Exclude actual tests, test helpers, fixtures, ADRs and design documents from the implementation size limit; do not exempt mixed implementation files wholesale.
- Apply `~/.agents/skills/readme-guide/SKILL.md` when creating or substantially changing the project README; write project documentation in plain English with complete sentences on single source lines.
- Apply `~/.agents/skills/design-baselines/SKILL.md` when changing lifecycle or business-record models; the transient process-lifecycle decision is recorded in the design.
- Use `~/.codex/skills/craftguild-rust-release/SKILL.md` for authorized publication and `~/.codex/skills/github-release-notes/SKILL.md` for Release descriptions.
- Use local Beads for task and verification evidence once the workspace is initialized; keep `.beads/` and private evidence ignored and local, without remote synchronization or Markdown task ledgers.

## Implementation contract

Use one Rust package and one distributed binary; keep internal modules cohesive rather than creating a workspace without a concrete need.
Use Rust 1.95.0, minimum Rust 1.95, edition 2024 and committed lockfiles.
Use the selected CraftGuild standards v0.6.2 at full revision `be63eefb44a850a01f4cc065c66fff2fe558ee18`; match all common-crate Git dependencies to that revision.
Acquire the matching verified initializer in a task-owned location during explicit setup; do not substitute an unrelated installed version or change global tools implicitly.
Run `make prime` after standards initialization, follow the generated repository-local CraftGuild skill and read relevant topics before configuring artifacts and gates.
Initialization alone is unfinished adoption; configure real source roles, asset ownership, adapters and acceptance before claiming conformance.

Rust owns server, CLI, filesystem, logging and binary acceptance assertions.
JavaScript and Playwright own interactive index behavior and browser acceptance.
Scripts may prepare resources and invoke commands; they must not become the implementation of product acceptance scenarios.
Keep a short feedback loop with focused tests, then run `make check` and actual artifact acceptance at integration.
Run Cargo operations sequentially in each target directory and preserve reusable caches.
Missing tools, zero discovered tests, skipped checks and checks not run are not passes.

## Isolation and publication

Tests own temporary document roots, destinations, listener ports and child processes; clean only those resources.
Do not start, stop or reconfigure existing services, replace installed binaries, inspect unrelated sibling projects, or use process-name-wide kills.
The intended repository is `craftguild/sazanka.rs`; the initial product version is 0.1.0 and registry publication is disabled.
Keep preparation, source/tag CI and v0.1.0 Release asset qualification private, then make the final repository public and verify anonymous retrieval and native public installation, as authorized by the owner on 2026-11-29.
Git staging, commits, tags, pushes, repository creation, publication, global installation and existing-service operations need authorization from the active request.
Never infer history-recreation or repository-replacement authority from ordinary initial implementation.
For authorized signing, use the release skill's approved personal key and exact verification rules; an actual signing or verification failure stops the whole release task until explicit human resumption.
At handoff, report changed files, relevant executed checks, unrun qualification and remaining work truthfully.

<!-- BEGIN BEADS INTEGRATION v:1 profile:minimal hash:1105d646 -->
## Beads Issue Tracker

This project uses **bd (beads)** for issue tracking. Run `bd prime` to see full workflow context and commands.

### Quick Reference

```bash
bd ready              # Find available work
bd show <id>          # View issue details
bd update <id> --claim  # Claim work
bd close <id>         # Complete work
```

### Rules

- Use `bd` for ALL task tracking — do NOT use TodoWrite, TaskCreate, or markdown TODO lists
- Run `bd prime` for detailed command reference and session close protocol
- Use `bd remember` for persistent knowledge — do NOT use MEMORY.md files

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md for details and anti-patterns.

## Agent Context Profiles

The managed Beads block is task-tracking guidance, not permission to override repository, user, or orchestrator instructions.

- **Conservative (default)**: Use `bd` for task tracking. Do not run git commits, git pushes, or Dolt remote sync unless explicitly asked. At handoff, report changed files, validation, and suggested next commands.
- **Minimal**: Keep tool instruction files as pointers to `bd prime`; use the same conservative git policy unless active instructions say otherwise.
- **Team-maintainer**: Only when the repository explicitly opts in, agents may close beads, run quality gates, commit, and push as part of session close. A current "do not commit" or "do not push" instruction still wins.

## Session Completion

This protocol applies when ending a Beads implementation workflow. It is subordinate to explicit user, repository, and orchestrator instructions.

1. **File issues for remaining work** - Create beads for anything that needs follow-up
2. **Run quality gates** (if code changed) - Tests, linters, builds
3. **Update issue status** - Close finished work, update in-progress items
4. **Handle git/sync by active profile**:
   ```bash
   # Conservative/minimal/default: report status and proposed commands; wait for approval.
   git status

   # Team-maintainer opt-in only, unless current instructions forbid it:
   git pull --rebase
   git push
   git status
   ```
5. **Hand off** - Summarize changes, validation, issue status, and any blocked sync/commit/push step

**Critical rules:**
- Explicit user or orchestrator instructions override this Beads block.
- Do not commit or push without clear authority from the active profile or the current user request.
- If a required sync or push is blocked, stop and report the exact command and error.
<!-- END BEADS INTEGRATION -->

<!-- BEGIN BEADS CODEX SETUP: generated by bd setup codex -->
## Beads Issue Tracker

Use Beads (`bd`) for durable task tracking in repositories that include it. Use the `beads` skill at `.agents/skills/beads/SKILL.md` (project install) or `~/.agents/skills/beads/SKILL.md` (global install) for Beads workflow guidance, then use the `bd` CLI for issue operations.

### Quick Reference

```bash
bd ready                # Find available work
bd show <id>            # View issue details
bd update <id> --claim  # Claim work
bd close <id>           # Complete work
bd prime                # Refresh Beads context
```

### Rules

- Use `bd` for all task tracking; do not create markdown TODO lists.
- Run `bd prime` when Beads context is missing or stale. Codex 0.129.0+ can load Beads context automatically through native hooks; use `/hooks` to inspect or toggle them.
- Keep persistent project memory in Beads via `bd remember`; do not create ad hoc memory files.

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md for details and anti-patterns.
<!-- END BEADS CODEX SETUP -->

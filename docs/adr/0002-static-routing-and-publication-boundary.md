# ADR-002: Static routing and the filesystem publication boundary

Status: Accepted.
Date: 2026-11-29.
Acceptance of this decision alone does not establish implementation or platform qualification.

## Context

Serving a directory grants network readers access to its published content.
The URL rules must be predictable, and a generated listing must obey the same publication policy as a direct file request.
Hidden paths and symlinks should not become accidental publication mechanisms.

## Decision

GET and HEAD address actual regular files and directories beneath the configured document root.
Directory requests without a trailing slash redirect with 308, preserving the query.
A publishable regular `index.html` takes precedence over a generated listing, including when `--enable-index` is present.
Without that document, the flag enables a generated listing; with the flag absent, the directory returns 403.
Missing, hidden, linked, inaccessible and unsupported objects return 404.
Other parsed methods return 405 with `Allow: GET, HEAD`.
Use the [design](../design.md) for the exact decoding, status, validator and range contracts.

Exclude every dot-prefixed path component from both enumeration and direct access after one percent-decoding pass.
Never follow symlinks reached inside the opened document root, including links to internal targets, directory ancestors or `index.html`.
The operator-selected root is resolved and opened once at startup; that capability defines the published tree for this process lifetime.
Walk each requested component using cap-std/cap-fs-ext nofollow operations and check the opened object's type before publishing it.
Reject special files without performing a blocking read/open on them.
Use this same backend for file HTTP responses, metadata, index-document lookup and generated directory enumeration.
Do not use a separate prefix-check/canonicalize-then-reopen path for any response.
Do not infer alternate filenames, recursively search directories or select a fallback application document.
Do not apply the generated index's restrictive CSP to operator-supplied HTML.

## Consequences

A hidden file stays unpublished even if someone knows its URL, and a listing does not reveal linked or hidden names.
Publication through symlink-based layouts is unsupported; replacing the root pathname requires a restart to select a new root.
Hard-linked regular files remain regular files, so operators are responsible for the contents placed in the tree.
Capability-backed open operations protect the boundary when a path is replaced with a symlink during a request.
Directory observations are not transactional snapshots; content can change between listing and following a link.
The implementation needs a small custom filesystem backend while retaining established HTTP streaming, conditional-request and range behavior.

ADR-004 adds the exact generated-index preview query as a deliberate exception to ordinary file-response selection, retaining the same safely opened-file publication boundary.

## Alternatives considered

Hiding names only in the index would still expose them through direct requests.
Following links only after a canonical-path containment check would leave a race between checking and reopening.
Automatically completing extensions or choosing a fallback document would add implicit routing beyond exact static paths.

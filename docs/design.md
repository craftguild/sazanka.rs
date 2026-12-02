# sazanka.rs design

Status: Accepted design, 2026-11-29.
Acceptance evidence and publication status are recorded in local Beads; acceptance of this design alone does not prove implementation or qualification.
Read the [ADR index](adr/README.md) for the decisions and [contributor instructions](../AGENTS.md) for the working rules.

## Product

sazanka.rs is a small standalone HTTP server for a directory of static files.
Its public command is `sazanka`; its intended repository is `craftguild/sazanka.rs` and its initial version is 0.1.0.
Keep preparation and v0.1.0 Release asset qualification private, then make the final repository public, following the owner's 2026-11-29 publication decision.
It runs in the foreground, streams files and writes access logs to stdout.
An optional generated directory index provides a polished way to browse published files.

The distributed executable needs no Rust, Node.js, Python, external assets or network access to start and serve local content.
The server supplies HTTP; an operator may place it behind a reverse proxy for HTTPS or access control.
It does not require any companion product.
Application execution, uploads, authentication, TLS termination, content building and proxy provisioning are outside the initial product.

## Command line

```text
sazanka serve --document-root PATH [--enable-index]
  [--bind-host HOST] [--bind-port PORT]
  [--trusted-proxy CIDR]... [--json]
```

| Argument | Contract |
| --- | --- |
| `--document-root PATH` | Required readable directory; a relative path is relative to the invocation working directory. |
| `--enable-index` | Generate a directory listing when that directory has no publishable `index.html`; default off. |
| `--bind-host HOST` | IP address or resolvable hostname; default `localhost`. |
| `--bind-port PORT` | Unsigned port from 0 through 65535; default 8080; 0 requests an OS-assigned port. |
| `--trusted-proxy CIDR` | Repeatable IPv4 or IPv6 network; default empty, trusting no proxy. |
| `--json` | JSON Lines access logs and runtime diagnostics; default human-readable output. |

Parse and validate arguments before opening the document root or listener.
Bind one listener using the supplied address or the first resolved address that binds successfully; report the actual bound socket address on stderr, including an assigned port.
An explicit IPv4 loopback address is useful when the intended listener is exactly `127.0.0.1`.
There is no implicit environment configuration, configuration file, daemon mode, PID file or persistent application data.
Usage errors exit 2, startup and runtime failures exit 1, and orderly signal shutdown exits 0.

Root invocation, root help, version aliases and `sbom` follow the selected CraftGuild CLI contract.
Render the ASCII banner from `sazanka.rs`, while the executable command remains `sazanka`.
Those paths must work without opening a document root or listener and without runtime tool discovery.
Subcommand help and usage errors remain human-readable even when `--json` is supplied.
Successful `serve` startup prints no banner or other non-access content to stdout.

Standalone examples, once implemented:

```sh
sazanka serve --document-root ./public
sazanka serve --document-root ./downloads --enable-index --bind-host 127.0.0.1 --bind-port 8080
sazanka serve --document-root /srv/www/site --bind-host 127.0.0.1 --trusted-proxy 127.0.0.1/32 --json
```

## Architecture and data flow

Use one Cargo package, an internal library for testable server logic and one `sazanka` executable.
Use clap for argument parsing, Axum/Tokio for HTTP and signal handling, tower-http 0.7.1 for static-file HTTP behavior, and cap-std/cap-fs-ext 4.0.3 for filesystem capabilities and nofollow access.
Resolve and lock compatible dependency versions during implementation; do not fork HTTP or filesystem libraries to recreate supported behavior.
Render generated HTML with Askama's HTML autoescaping, compile Tailwind CSS 4.3.5 during development/build, and use small vanilla JavaScript for index interactions.

Keep responsibilities separate: CLI/startup, safe filesystem access, HTTP routing/file responses, index rendering/assets and access-log completion/writing.
The request path is:

```text
TCP peer and parsed HTTP request
  -> reserve bounded access-log completion capacity
  -> method and path validation
  -> capability-based file/directory resolution
  -> file response, generated listing, redirect or error
  -> body completion/abort accounting
  -> one access record to the stdout writer
```

Use `ServeDir::with_backend` with the safe filesystem backend and an outer routing layer for directory listings and explicit status handling.
The outer layer and backend must share the same path rules, and the backend must enforce them even for internally selected `index.html` paths.
Disable extension completion, precompressed-file discovery and fallback-page routing.
Handle the original request target separately from any internal file selection so logs remain accurate.
Blocking directory operations and enumeration belong outside asynchronous executor workers; file bodies stream through bounded chunks rather than whole-file reads.

### Process lifetime

The only process-lifecycle phases are transient `starting`, `serving`, `draining` and `exited`.
Startup owns `starting -> serving` after the root, log writer and listener are ready; startup failure goes directly to `exited` with failure.
The first SIGINT/SIGTERM or fatal runtime error owns `serving -> draining`; repeated signals are idempotent and do not restart the deadline.
Shutdown owns `draining -> exited` after the bounded drain/flush procedure.
Record runtime phase changes and failure reasons in stderr diagnostics for the lifetime of this process.
There is no persistent business entity or state to recover, so no database or durable transition-history table is appropriate; directory entries and log records are not Header-Detail business aggregates.

## HTTP and filesystem contract

### URL resolution

Support GET and HEAD; other parsed methods return 405 with `Allow: GET, HEAD` before filesystem access.
Use only the URI path for file lookup; retain the original path and query for logging and redirects.
The exact query `sazanka-preview=1` selects the generated-index thumbnail extension described in ADR-004; other query strings retain ordinary static-file behavior.
Percent-decode each path component once before validation, never recursively, and treat `+` as a literal plus.
Reject malformed percent encoding and invalid UTF-8 with 400.
Reject `.` and `..`, any dot-prefixed component, NUL, backslash and a slash decoded inside one component with 404.
Ignore empty components during lookup; never construct an absolute filesystem path from a decoded request.
Non-UTF-8 filesystem names are omitted from listings and are not supported by direct URLs.

| Resolved target | Result |
| --- | --- |
| Readable regular file | Stream the file; infer Content-Type from its extension, with `application/octet-stream` as fallback. |
| Directory without trailing `/` | 308 to a root-relative path with `/` appended, preserving the query. |
| Directory with publishable regular `index.html` | Serve `index.html`, including when `--enable-index` is present. |
| Directory without publishable `index.html`, index enabled | 200 generated listing. |
| Directory without publishable `index.html`, index disabled | 403. |
| Missing, hidden, linked, inaccessible or unsupported object | 404. |
| Unexpected filesystem failure | 500 and a diagnostic without exposing a filesystem path in the HTTP response. |

Build redirect paths from validated, URL-encoded components with exactly one leading `/`; never emit a scheme-relative `//host` Location or derive its authority from request headers.
A linked or hidden `index.html` is not publishable; it must never be followed.
Directories named `index.html` are also not index documents.
An internal `index.html` lookup does not change the URL seen by the client.
URLs address actual files and directories; `/about` does not select `about.html`.
Use plain generic error bodies; HEAD has the same response headers/status as GET and no response body.
Do not add a restrictive generated-index CSP to user-supplied HTML pages.

### File responses

Use the library's Last-Modified/If-Modified-Since behavior and single byte-range responses, including 206 and 416.
Configure valid multi-range requests to be ignored and served as a full 200 response; malformed ranges remain errors under the library contract.
Do not introduce content hashing, custom ETags, server-side compression or a content cache in the initial implementation.
Generated listings use `Cache-Control: no-store`; ordinary file freshness uses the static-file library's validators without a custom long-lived cache policy.
A disconnect or read error after response headers have been sent terminates the body and records an incomplete access outcome; it cannot change an already-sent status to 500.

### Filesystem boundary

Resolve and open the operator-supplied document root once at startup, retaining its directory capability for the process lifetime.
Symlinks in the operator-supplied root path may resolve at startup; symlinks reached from requests inside that opened root are never followed.
Open every requested directory component with nofollow, and open the leaf with nofollow before checking its type from the opened handle.
Only regular files and real directories are publishable; sockets, FIFOs, devices and other special objects return 404 without blocking an open.
Use the same capability-based operations for directory metadata, enumeration, `index.html` and file streaming.
Do not rely on `canonicalize`/prefix-check followed by a path-based reopen; concurrent link replacement must not expose another location.
Copy file metadata from the opened file handle used for the response wherever possible.

Directory listings are current observations rather than atomic snapshots; an entry can disappear or change before a later request.
Hard links to regular files are treated as regular files; ownership of what is placed inside the document root remains with the operator.
Replacing the root pathname does not retarget the retained capability; restart the server to select a replacement root directory.

## Generated directory index

The index shows the current directory, breadcrumbs bounded by the document root, a parent navigation row below the root, type icons, filenames, file sizes and modification times.
Below the document root, show a pinned `..` row first in the table, linked to the canonical parent URL; omit it at the root.
Keep this navigation row outside all sorting and content counts.
Make the whole area of each file, directory and parent row a native link target, including size/modified cells and row padding, with keyboard focus and JavaScript-disabled navigation.
Show directories before files; the initial sort is name ascending using a stable, case-insensitive comparison with the original name as a tie-breaker.
Provide name, size and modification-time sorting in both directions, keeping directories first; directory sizes display an em dash and do not cause recursive scans.
Clicking the Name, Size or Modified column heading selects ascending order; clicking the active heading reverses its direction.
The entire area of each heading cell, including its padding, activates that column's sort button, with keyboard focus drawn inside the cell boundary.
Keep directories before files in every ordering, show the direction with Lucide chevron-up/down SVG icons and expose the active order through aria-sort.
Do not include search, a separate sort selector, a branding section or a visible directory heading below the breadcrumbs.
Show a distinct empty-directory state.
Render a usable initially sorted table and links without JavaScript; column sorting activates when JavaScript is available.
The root breadcrumb is `Home` with a Lucide home icon.
Wrap complete breadcrumb labels within the available width, including long unbroken and Japanese directory names, without creating page-wide horizontal overflow.
All typography uses Tailwind `text-sm`, and every Lucide SVG uses width and height `1em`, matching the react-icons default size without introducing a React runtime.
Column headings use regular font weight rather than the browser's default bold table headings.
Separate column labels from sort icons with a half-rem gap.
Sort-direction icons sit in transparent rounded containers; active chevrons use the rose key color and inactive chevrons use a neutral foreground in both themes.
Display modification times using the browser's locale and local time zone when JavaScript is available.
Retain the UTC instant in a semantic time element and use an explicit UTC display as the JavaScript-disabled fallback; sorting compares the original instants.
Preserve the full filesystem timestamp as a signed integer nanosecond key and compare it with BigInt in the browser, retaining filename tie-breaking only for identical instants.
For type-specific file icons, prefer a specific MIME type from the same extension lookup used by static-file serving.
When the extension is unknown or yields only application/octet-stream, inspect at most the first 64 KiB from the already safely opened regular-file handle using embedded signature and ASCII/UTF-8 text detection.
A sampling boundary must not misclassify otherwise valid UTF-8 solely because its final character is incomplete.
Choose the filename icon from that same detected MIME type, using the pinned Lucide file-icon family for images, audio, video, archives, code, JSON, configuration, documents, spreadsheets, presentations, fonts, databases and executables/scripts.
Keep the shared rose foreground and 1em size so the file icons match the navigation and sorting controls.
Directories use a folder icon, unrecognized data uses a file-question-mark icon, and recognized types without a specialized category use the generic file icon.
Render these fixed inline SVGs on the server so type-specific icons also work with JavaScript disabled and without additional asset requests.
This is advisory listing metadata, with no runtime file command, libmagic installation, path-based reopen or whole-file read; it does not change the extension-based HTTP Content-Type contract.
Propagate actual read failures through the existing filesystem error path rather than representing them as an unknown format.
Use an outer rounded-md container with the existing border and shadow, containing a scrollable left table for Name, Size and Modified and a fixed-width right action table.
The action table has a visually empty header and shows only a Lucide magnifier for eligible files; it remains visible at narrow phone and tablet widths while only metadata scrolls.
Keep both tables in the same sorted order and synchronize row/header heights as metadata wraps, fonts load or the viewport changes; keep a blank matching parent row in the action table.
Keep the Name column within the metadata table's responsive width and show filenames on one line, truncating long labels with an ellipsis while retaining the full name in the link text and title.
Do not display another magnifier beside the filename, and do not trigger previews by hovering the metadata row.
Keep each formatted Size value and its unit on one line, with enough column width for common long values.
Keep Modified dates and times on one line, reserving enough column width to avoid overlapping adjacent values and using the metadata table's horizontal scroll on small screens.
The footer contains only the item count.
The page title joins the breadcrumb labels with ` > `, showing `Home` at the root and titles such as `Home > release > xxx` below it, with no product label.
These presentation decisions follow the owner's 2026-11-29 feedback and supersede the initial search/selector presentation.

Use neutral stone/slate surfaces and a restrained rose accent inspired by sazanka, the winter flower.
Use a rounded-md table frame, restrained shadow-sm treatment and IBM Plex Mono as the primary typeface throughout the generated index, with embedded IBM Plex Sans JP as the Japanese glyph fallback.
Embed the complete Regular and Medium WOFF2 faces from both pinned official font packages as data URLs, retaining the OFL-1.1 notice.
Support desktop and narrow mobile layouts, system light/dark preference, visible keyboard focus, accessible control labels and readable contrast.
Provide uncached hover/focus previews for eligible JPEG, PNG, GIF, WebP and PDF files, following [ADR-004](adr/0004-uncached-media-previews.md).
Place a fixed Lucide search icon in the eligible row's action cell; the metadata row remains a native link.
After a 300ms action-cell hover delay, fetch a newly generated PNG fitting within 320 by 320 pixels and show it in a noninteractive bubble whose arrow points at the cursor tip.
While generation is pending, show a rose loading circle and retain the loading status as screen-reader-only text; respect reduced-motion preference.
Choose above or below according to the larger available viewport space, clamp the bubble within the viewport and keep its direction stable until dismissal.
Keyboard focus uses the magnifier button as its anchor; touch navigation does not trigger hover previews.
Use an independent magnifier button with a 44px touch target in the action table, outside the native metadata row link.
On phones and tablets, tapping this button opens a native modal bottom sheet with the filename, thumbnail/loading status and a Lucide close button; explicit mouse/keyboard activation uses the same sheet.
Start sheet requests immediately, contain focus, prevent background scrolling and adapt to orientation changes within the viewport and bottom safe area.
Keep at least 12px between the sheet and either horizontal screen edge, and set its header height to 44px.
Close on its close button, backdrop tap, native cancel/Escape or navigation, restoring focus to its opener and aborting/revoking the current preview.
Share one current request/object URL between the sheet and hover bubble; retain no persistent UI history or business entity beyond this page interaction.
Show the action table when JavaScript enables previews; without JavaScript, retain the native metadata listing and omit preview controls.
Dismiss on leave, blur, Escape, scroll, resize, sorting or navigation; abort pending fetches, revoke the current blob URL and ignore stale completions.
Do not retain thumbnails or parsed documents between interactions, and do not fetch remote fonts or icon services.
The exact preview query requires `--enable-index`, returns 404 for unpublished paths/directories, 415 for unsupported formats, 413 for size/pixel limits, 422 for invalid media, 503 when busy and 504 when generation exceeds two seconds.
GET and HEAD thumbnail requests use the same generation/headers, with no response body for HEAD; successful PNG responses use `Cache-Control: no-store` and `X-Content-Type-Options: nosniff`.
Limit each server to one generator, 32 MiB encoded input, 25 million raster source pixels and 512 KiB encoded output, using a short-lived same-binary child and the already safely opened file handle.
PDF parsing/rendering is isolated from the server and killed on timeout/cancellation; the limits are not an absolute PDF heap quota.
No thumbnail disk or memory cache is introduced, and no universal 1–10ms latency is promised.

HTML text and attributes must be escaped by their context; encode each filename as a URL segment rather than concatenating raw names into links.
JavaScript reads inert escaped attributes and updates text through safe DOM APIs, never interpreting filenames as HTML.
Keep JavaScript outside HTML attributes, use fixed embedded Lucide SVG icons, and avoid user-controlled inline CSS or script text.
Embed the compiled CSS and fixed JavaScript into each generated page, avoiding reserved public asset URLs that could collide with document-root files.
Only fixed build-owned CSS, JavaScript and Lucide SVG assets may bypass template text escaping; filenames and other request/filesystem values must never use an unescaped template insertion.
Apply a generated-index-only Content Security Policy with hashes for the fixed script and stylesheet, data-only font sources, same-origin preview connections, blob image sources, no external resource fetches and no inline event handlers.

### Asset build

Use Node.js 24 and npm for development/build only, with exact Tailwind and CLI versions and a committed npm v3 lockfile.
Use an npm build command to compile CSS and copy the fixed JavaScript into an ignored generated asset directory before Rust preparation/sealing.
Declare source templates, CSS/JavaScript inputs, asset build configuration and generated outputs in the standards artifact inventory.
Build scripts only verify and embed prepared inputs; they must not run nested Cargo, npm installation or network downloads.
Canonical setup explicitly prepares locked Cargo/npm dependencies and any browser-test dependencies; ordinary builds never install tools.
Retain the applicable Tailwind, Lucide and IBM Plex notices and record the shipped generated CSS, icons and fonts with supplemental component evidence in the binary SBOM.
Build/test-only tools that contribute no shipped code are not runtime SBOM components.

## Access logs and diagnostics

### Output contract

Only access records go to stdout while serving; runtime startup, shutdown and failure diagnostics go to stderr.
Default access output follows the standard combined layout:

```text
remote_addr - remote_user [time_local] "request" status body_bytes_sent "http_referer" "http_user_agent"
```

Use the effective client IP for `remote_addr`, a fixed `-` for unsupported `remote_user`, and `-` for missing optional headers.
Format `time_local` as `dd/Mon/yyyy:HH:mm:ss +0000` in UTC, captured when the parsed request is admitted.
The request field includes the original method, request target including query, and HTTP version.
Use nginx-style default byte escaping for quote, backslash, control and non-ASCII bytes so one request cannot inject another line.
Never log Authorization, cookies or request bodies.

With `--json`, output one compact JSON object per line with these fields:

| Field | Type and meaning |
| --- | --- |
| `remote_addr` | String; selected client IP without a port. |
| `remote_user` | Null; the server does not authenticate users. |
| `time_local` | String; the UTC timestamp format defined above. |
| `request` | String; original method, target and version. |
| `status` | Number; the response status selected for the request. |
| `body_bytes_sent` | Number; body bytes yielded to the HTTP transport, excluding headers. |
| `http_referer` | String or null when absent. |
| `http_user_agent` | String or null when absent. |
| `peer_addr` | String; actual TCP peer IP without a port. |
| `client_ip_source` | `peer`, `cf_connecting_ip` or `cf_connecting_ipv6`. |
| `completion` | `complete`, `aborted` or `error`. |

JSON encoding provides line-safe escaping; represent invalid UTF-8 header bytes with printable byte escapes before encoding.
`body_bytes_sent` is application-body accounting, not proof that the remote client acknowledged those bytes.
HEAD, 304 and other bodyless responses record zero body bytes.
Finalize one access record when the body completes, fails or is dropped after cancellation; include redirects and error responses.
If a request is canceled before a response status is selected, record 499 with `completion: "aborted"` as a log-only status, without attempting to send a new response.
HTTP parser failures that never become an admitted request are outside this access-record contract.

Runtime JSON diagnostics contain `timestamp` (RFC 3339 UTC), `level`, `event`, `message` and event-specific fields such as `listen_addr` or `reason`.
Human diagnostics carry equivalent operational information without a stable text-layout contract.

### Trusted proxy policy

No peer is trusted by default, even if it supplies forwarding headers.
Match the actual TCP peer against the explicitly configured CIDRs before considering Cloudflare's client-IP headers.
For matching peers, accept exactly one valid bare IP address in `CF-Connecting-IP`; reject lists, ports, zone identifiers and duplicate header fields as unusable metadata.
Missing or unusable metadata falls back to the actual peer IP without rejecting the HTTP request.
Always ignore `X-Forwarded-For`, `Forwarded`, `X-Real-IP` and `True-Client-IP` for client-IP selection.

If a valid `CF-Connecting-IP` is a Class E pseudo IPv4 address in `240.0.0.0/4`, prefer one valid `CF-Connecting-IPv6` value containing IPv6.
For this pseudo-address case, missing or unusable IPv6 metadata falls back to the peer rather than reporting a synthetic address as a visitor IP.
Otherwise use the valid `CF-Connecting-IP` and ignore `CF-Connecting-IPv6`.
Record the selected source and actual peer in JSON so operators can distinguish header-derived identity from the connection.
CIDR trust identifies an allowed network peer, not a particular local process or an authenticated visitor.
Worker subrequests can have different header semantics; the logged IP is the selected protocol value, not a separate identity guarantee.

### Backpressure and shutdown

Use one stdout writer and a bounded access-record channel; never silently discard records when the channel is full.
Reserve completion capacity before dispatching an admitted request so response-body destruction can submit its final record without awaiting inside `Drop`.
When capacity is exhausted, wait before dispatching more requests rather than allocating an unbounded backlog of access records.
On a stdout write failure, report a fatal stderr diagnostic, stop accepting work and terminate with exit 1.
Do not add file logging, log rotation, metric-history storage or a logging service.

On SIGINT/SIGTERM, stop accepting requests and give active responses at most five seconds from the first signal to complete.
Abort remaining responses at that deadline, finalize their incomplete access records, then allow at most one additional second for log flushing.
Do not wait indefinitely for keep-alive connections, a blocked stdout writer or a writer-thread join.
A normal signal shutdown with a successful flush exits 0; a fatal error or flush timeout exits 1 and emits a diagnostic where stderr is writable.
Shutdown diagnostics are best effort and must not extend the drain/flush deadline when stderr is blocked.
Forced termination, output failure and expiration of the final flush deadline cannot guarantee log delivery; expose that failure instead of claiming a successful flush.

## Build and distribution

Use Rust/Cargo 1.95.0, minimum Rust 1.95, edition 2024 and `publish = false`.
Pin standards v0.6.2 and every selected common-crate Git dependency to `be63eefb44a850a01f4cc065c66fff2fe558ee18`.
Use the matching verified initializer in a task-owned location for explicit adoption and then the pinned repository entry for normal operations.
Configure schema 2 standard Rust outputs, one product artifact/release group, actual source roles, Rust/npm adapters, asset preparation and product acceptance.
Generic engine, banner, SBOM, receipt and measurement behavior stays with standards; this product verifies its actual binary and embedded assets.
Quality gates include Rust formatting, Clippy, Rust tests, JavaScript type checking/linting, UI tests and the implementation-size assessment.
Declare npm package metadata as private build tooling, not an independently published product or release-version authority.

| Distributed target | Qualification |
| --- | --- |
| `aarch64-apple-darwin` | Native macOS Apple silicon build and actual binary/installer acceptance. |
| `x86_64-unknown-linux-gnu` | Native Linux x86_64 GNU build and actual binary/installer acceptance. |

Record the actual native OS versions and runtime-library requirements with release evidence; a target triple alone is not a claim about every OS release.
There is no numeric throughput, latency or CPU qualification target in v0.1.0.
File streaming and bounded log buffering are correctness/resource properties, not a benchmark campaign.

The GitHub Release must contain both target binaries, matching CycloneDX sidecar SBOMs and target-specific SHA-256 checksums.
Use the standards-generated POSIX installer with `transport = "curl"`, anonymous public Release downloads, checksum verification and task-owned test destinations.
Current installation documentation uses the default-branch/latest route; versioned Release instructions use that release's tagged installer and fixed version.
No token argument, credential storage, global installation or OS service registration belongs to ordinary acceptance.
Use the shared release skill for signed commits/tags, exact-SHA CI, actual asset checks and remote readback during a separately authorized release task.
Do not recreate Git history or replace a repository without explicit authorization for that operation.

## Acceptance contract for implementation

These are product acceptance requirements, not claims of executed checks or a task-status ledger.
Select focused tests at the cheapest layer that protects each behavior; keep backend assertions in Rust and browser interaction assertions in JavaScript/Playwright.
Tests use unique temporary roots, port 0, owned child processes and temporary installer destinations.

| Area | Required scenarios |
| --- | --- |
| CLI and startup | Required/malformed arguments, unreadable/non-directory root, bind failure, actual assigned port, stdout/stderr separation, exit codes and offline help/version/SBOM. |
| File HTTP | GET/HEAD, MIME fallback, a streamed large file, 304, valid/invalid/unsatisfiable single ranges, ignored valid multi-range, 405 and query-preserving directory redirects with one leading slash. |
| Directory routing | Existing `index.html` wins with either flag value, generated listing only when enabled, empty directory, missing path, unpublishable index and 403/404 distinctions. |
| Publication boundary | Hidden files/directories, encoded dot paths and traversal, encoded separators, final/parent/internal/external/broken/index symlinks, nonblocking rejection of special files and controlled link-replacement races. |
| Names and rendering | Spaces, plus signs, Unicode, quotes, angle brackets, ampersands and control characters; links stay within the root and filenames cannot execute HTML or script. |
| Proxy metadata | Trusted/untrusted peers, default trust-none, IPv4/IPv6 CIDRs, absent/malformed/list/duplicate headers, valid IPv6, pseudo IPv4 recovery/fallback and ignored forged forwarding headers. |
| Access logs | Combined escaping, parseable JSON field types, effective IP/peer/source, body bytes for HEAD/completed/aborted streams, error records and exactly one completion record per admitted request. |
| Failure and signals | Bounded logger saturation with backpressure, slow/closed stdout, single fatal diagnostic path, active and keep-alive shutdown, repeated signals, drain/flush deadlines and truthful exit status. |
| Browser index | Desktop/mobile, light/dark, initial ordering, both directions for every column heading, breadcrumbs/parent links, empty state, keyboard focus, JavaScript-disabled navigation, loaded IBM Plex Mono with Japanese fallback, embedded Lucide icons and no external asset fetches. |
| Actual artifacts | Native debug/release acceptance, clean-source release identity, full commit/target/profile, embedded versus sidecar SBOM equality, embedded CSS/license evidence and checksum-verified public installer/uninstall. |

Before implementation handoff, run the configured `make check`, apply code-size with tokei 15.0.0 and record any remaining implementation or verification limit in local Beads.
Before public cutover, qualify the exact release SHA on both native targets, verify signed objects and actual assets, and read back private visibility and Release contents.
After the authorized public cutover, verify anonymous source/dependency retrieval and exercise the tagged public curl installer/uninstall in temporary destinations on both native targets.
Do not claim Linux acceptance from a macOS run, historical CI for changed inputs, or execution of a gate absent from the scaffold.

## References

- [ADR-001: Single binary and embedded index assets](adr/0001-single-binary-and-embedded-index.md).
- [ADR-002: Static routing and filesystem publication boundary](adr/0002-static-routing-and-publication-boundary.md).
- [ADR-003: Access logs and explicit trusted proxies](adr/0003-access-logs-and-trusted-proxies.md).
- [Pinned CraftGuild architecture](https://github.com/craftguild/standards.rs/blob/be63eefb44a850a01f4cc065c66fff2fe558ee18/docs/design/architecture.md) and [release v0.6.2](https://github.com/craftguild/standards.rs/releases/tag/v0.6.2).
- [tower-http ServeDir](https://docs.rs/tower-http/0.7.1/tower_http/services/fs/struct.ServeDir.html) and [Backend](https://docs.rs/tower-http/0.7.1/tower_http/services/fs/trait.Backend.html).
- [cap-fs-ext DirExt](https://docs.rs/cap-fs-ext/4.0.3/cap_fs_ext/trait.DirExt.html) and [OpenOptionsFollowExt](https://docs.rs/cap-fs-ext/4.0.3/cap_fs_ext/trait.OpenOptionsFollowExt.html).
- [Askama template escaping](https://askama.rs/en/stable/template_syntax.html#html-escaping).
- [Tailwind CLI](https://tailwindcss.com/docs/installation/tailwind-cli) and [v4.3.5](https://github.com/tailwindlabs/tailwindcss/releases/tag/v4.3.5).
- [Combined access log layout and default escaping](https://nginx.org/en/docs/http/ngx_http_log_module.html#log_format).
- [Cloudflare request-header semantics](https://developers.cloudflare.com/fundamentals/reference/http-headers/) and [Pseudo IPv4](https://developers.cloudflare.com/network/pseudo-ipv4/).

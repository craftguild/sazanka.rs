# Operation

Run `sazanka serve --document-root PATH` in the foreground.
Relative roots are relative to the invocation directory; the opened directory capability remains the root until the process exits.
Replacing that pathname does not retarget a running process.
The executable prints its actual bound address on stderr, including a port assigned with `--bind-port 0`.

Only GET and HEAD are supported.
Files support Last-Modified validation and single byte ranges; valid multi-range requests receive a full response.
Directories redirect to a trailing slash while preserving the query.
A readable regular `index.html` wins, even with `--enable-index`; otherwise that flag enables a generated listing.
Hidden components, symbolic links, special files and inaccessible objects return 404.
Non-UTF-8 filenames are unsupported, and hard links remain ordinary files under the operator's control.

Generated pages include their CSS, JavaScript, Lucide SVG icons, IBM Plex Mono fonts with Japanese fallback and license notices.
File icons follow the detected listing type, with distinct Lucide shapes for common media, archives, code, documents and other categories; unrecognized files use a question-mark file icon.
Their Content Security Policy authorizes only the fixed stylesheet and script hashes.
Operator-supplied HTML retains its own content policy.
Modified times use the browser's local time zone; without JavaScript, the explicit UTC fallback is shown.
The pinned `..` table row navigates to the parent below the document root.
File icons prefer a specific extension-derived MIME type, then check a bounded file prefix for signatures or ASCII/UTF-8 text, and use a question-mark file icon if the content still cannot be identified.
Type detection uses the safely opened file handle and embedded Rust code; it needs no external file command or runtime database.
The listing classification does not change HTTP Content-Type headers.
The table scrolls horizontally within its frame on narrow screens.
Every listing row is clickable across its full area, with a native link for keyboard and browser link actions.
The listing remains navigable with JavaScript disabled; column-heading sorting activates when JavaScript is available.

## Logging

Stdout contains only combined-format access records, or compact JSON Lines with `--json`.
Each admitted request receives one completion record after the body completes, fails or is canceled.
JSON adds `peer_addr`, `client_ip_source` and `completion` to the combined-format fields.
The byte count measures application body bytes yielded to HTTP transport.
HEAD and other bodyless responses count zero bytes.
Requests canceled before a status is selected use the log-only status 499.
Authorization, cookies and bodies are not logged.

Forwarded identity is disabled by default.
Repeat `--trusted-proxy CIDR` for explicitly permitted TCP-peer networks.
For those peers only, one valid bare `CF-Connecting-IP` value can select the client IP.
A pseudo IPv4 address in `240.0.0.0/4` requires one valid `CF-Connecting-IPv6` value; otherwise the peer is used.
Duplicate, missing or malformed metadata falls back to the peer.
Other forwarding headers are ignored.
Trusting a network is not visitor authentication.

## Shutdown and failures

SIGINT or SIGTERM stops acceptance and allows active responses five seconds from the first signal to drain.
Remaining responses are aborted at that deadline, followed by at most one additional second for access-log flushing.
Repeated signals do not restart the deadline.
A bounded completion channel backpressures request admission when stdout is slow.
A failed stdout write is fatal; a blocked writer cannot hold process shutdown indefinitely.
Diagnostics use a separate bounded, best-effort stderr writer so a blocked stderr cannot extend shutdown.

Usage errors exit 2.
Startup failures, fatal output errors and unsuccessful flushing exit 1.
An orderly signal shutdown with successful flushing exits 0.
Forced termination, output failure and the final flush deadline can prevent log delivery.

# Operation

## Media previews

The generated index can preview JPEG, PNG, GIF, WebP and the first page of a PDF when `--enable-index` is enabled.
A Lucide magnifier in the fixed action column marks eligible files; hover that cell briefly or focus its button with the keyboard to request a preview.
The noninteractive bubble points at the cursor and uses the side with more vertical space, while clicking the metadata row still opens the original file.
Name, Size and Modified scroll horizontally in the left table, while the right action table stays visible at every screen width.
The outer container keeps the rounded frame and shadow; row heights and sorted order stay aligned between both tables.
Filenames stay on one line and long labels end with an ellipsis; their full names remain in the link text and title.
Size and Modified values also stay on one line, with horizontal scrolling for metadata on narrow screens.
On phones and tablets, tap the magnifier button to open a preview sheet from the bottom of the screen; tapping the rest of the row still opens the original file.
The sheet starts loading immediately and closes with its close button, a tap on the backdrop or Escape, returning focus to its magnifier button.
It contains keyboard focus, prevents background scrolling and adapts to orientation changes; the button also works with a mouse or keyboard.

Every interaction generates a fresh PNG fitting within 320 by 320 pixels; decoded images, parsed PDFs and generated thumbnails are not cached between requests.
The browser also avoids response caching and releases its current blob URL on dismissal.
The exact query `?sazanka-preview=1` selects the thumbnail response on an existing published file; all other queries keep ordinary static-file behavior.
Hidden paths, symlinks and special files remain unpublished, and no reserved asset pathname is introduced.

Generation uses the safely opened file in a short-lived child of the same executable, with no external PDF tool or runtime download.
Each server admits one generator at a time, with a two-second deadline, a 32 MiB input limit, a 25-million-pixel raster limit and a 512 KiB PNG output limit.
These limits do not establish an absolute PDF heap quota or a universal 1–10ms response time; compressed PDF resources can require more temporary memory inside the child.
An unavailable preview leaves ordinary file access unchanged.
Preview errors use 413 for input/pixel limits, 415 for unsupported media, 422 for invalid rendering, 503 when busy and 504 on the generation deadline.
GET and HEAD use the same generation/headers, with an empty body for HEAD; preview responses use `Cache-Control: no-store`.
Escape, scrolling, resizing, sorting or leaving the interaction dismisses the hover bubble and cancels pending work.
Closing the preview sheet also cancels pending work and releases its current blob URL.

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
Every metadata row is clickable across its full area, with a native link for keyboard and browser link actions.
The listing remains navigable with JavaScript disabled; column-heading sorting activates when JavaScript is available.
The action table is shown when JavaScript enables previews; without it, the metadata table remains a native file listing.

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

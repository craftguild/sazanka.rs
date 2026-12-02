# ADR-004: Uncached media thumbnails for the generated index

Status: Accepted for implementation by the owner, 2026-12-01.
This decision extends ADR-001 and ADR-002 only for generated-index previews; it does not establish release or platform qualification.

## Decision

With `--enable-index`, recognize the exact query `sazanka-preview=1` on an existing published file as an uncached thumbnail request.
Keep all other queries and paths under the existing static-file contract; reserve no asset pathname and retain the capability-based nofollow file opening.
Offer JPEG, PNG, GIF, WebP and first-page PDF previews for inputs up to 32 MiB, rendered to a PNG fitting within 320 by 320 pixels.
Show a fixed embedded Lucide search icon for eligible files in the action table, without replacing the native metadata row link.

Each request passes the already opened file through stdin to a private mode of the same executable; it never reopens a request-supplied pathname.
Run at most one generator per server, reject excess work with 503, and kill/reap the child after a two-second generation deadline.
Bound image dimensions to 25 million source pixels and encoded output to 512 KiB; retain no input, document, decoded image or thumbnail cache across requests.
These input/output/concurrency limits are not an absolute PDF heap limit: compressed PDF resources may use more temporary memory inside the short-lived child.
Use embedded Rust decoders/renderers and font fallbacks without external tools, native PDF libraries, runtime asset downloads or persistent application data.
Preview failure must leave ordinary file access usable; the generated preview response and browser fetch both disable caching.

The browser waits 300ms before requesting a hovered action cell, or requests after keyboard focus on its magnifier button, and keeps only the current preview object URL.
Anchor the bubble's arrow to the pointer tip, choose the side with more vertical viewport space, constrain its size/position to the viewport and keep the chosen side stable until dismissal.
Leaving the row, scrolling, resizing, sorting, pressing Escape, losing focus or navigating dismisses the preview and aborts pending work; stale responses never replace the current preview.
Touch navigation remains a native file link and does not activate hover previews.
The owner's 2026-12-02 feedback adds a separate magnifier button that opens a modal bottom sheet on phones and tablets, with immediate loading, focus containment, background scroll locking, close/backdrop/cancel dismissal and focus restoration.
Explicit mouse or keyboard activation uses the same sheet; hovering or focusing the action control retains the bubble.
The owner's refined layout places a scrollable metadata table and fixed action table in one rounded/shadowed container, with synchronized row heights and sort order and a visually empty action header.
Remove filename magnifiers and metadata-row hover activation; the action table remains visible at phone widths when JavaScript enables previews.
Both presentations share one current request and object URL, and closing the sheet aborts pending work and revokes the URL.
Keep the bubble noninteractive so the existing whole-row link remains the click target.
Allow only same-origin preview fetches and blob images in the generated-page CSP, while retaining hashed fixed scripts/styles and embedded fonts.

## Lifecycle and qualification

The UI states are transient `idle`, `waiting`, `loading`, `ready` and `unavailable`, owned by the current row interaction and discarded on dismissal.
The generator lifetime is transient `starting`, `generating` and `exited`; timeout or cancellation kills the owned child, and admission capacity is released rather than queued indefinitely.
HTTP completion records and failure diagnostics provide process-lifetime evidence; there is no business entity, durable transition-history table or Header-Detail aggregate.
The local feasibility measurements are diagnostic only; no universal 1–10ms performance gate is introduced.
Rust acceptance covers real thumbnail bytes, first-page selection, unchanged publication boundaries, uncached regeneration, input rejection and child cancellation/deadlines.
Playwright covers icons, actual previews, pointer-relative placement, viewport containment, stale/cancelled requests, keyboard/touch behavior and preserved native navigation.

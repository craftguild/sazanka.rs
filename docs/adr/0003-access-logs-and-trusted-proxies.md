# ADR-003: Access logs and explicitly trusted proxies

Status: Accepted.
Date: 2026-11-29.
Acceptance of this decision alone does not establish implementation or platform qualification.

## Context

Operators need useful access logs from a standalone foreground server.
A reverse proxy can make the TCP peer differ from the visitor address, while an arbitrary client can also send forwarding headers.
Logging must remain understandable when a response is interrupted or the output destination is slow or unavailable.

## Decision

Write only access records to stdout and runtime diagnostics to stderr.
Use the standard combined access-log layout by default and compact JSON Lines with `--json`.
Record one access event at response-body completion, error or cancellation, including status and body-byte accounting.
JSON additionally carries the actual peer, client-IP selection source and completion outcome, using the exact fields in the [design](../design.md).
Escape untrusted request/header data so it cannot introduce extra records.
Do not record authentication headers, cookies or bodies.

Add repeatable `--trusted-proxy CIDR` with no trusted peers by default.
Only a matching actual TCP peer may supply client identity through a single valid `CF-Connecting-IP` header.
Recover original IPv6 from a single valid `CF-Connecting-IPv6` only for the Class E pseudo-IPv4 case; fall back to the peer when that recovery metadata is unusable.
For missing, duplicate, malformed or untrusted metadata, use the peer rather than rejecting the content request.
Ignore generic forwarding chains and other client-IP headers for this selection.
The server works without a proxy; the optional header protocol does not authenticate a visitor or identify a particular process sharing a trusted host.

Use a single stdout writer with bounded completion capacity reserved before request dispatch.
Capacity exhaustion backpressures admission instead of silently dropping logs or accumulating an unbounded log backlog.
A stdout write failure is a fatal runtime error, reported on stderr where possible, followed by exit 1.
On SIGINT/SIGTERM, stop acceptance, drain responses for at most five seconds, abort remaining bodies, and allow at most one additional second to flush logs.
Repeated shutdown signals do not reset the deadline; an unsuccessful final flush exits 1.
The process-lifetime decision and exceptions to guaranteed log delivery are explicit in the design.

## Consequences

The default configuration does not accept a forged visitor address from an arbitrary forwarding header.
Operators explicitly choose the trusted network boundary; trusting loopback also trusts other processes able to connect from that address.
JSON allows a reader to distinguish a selected visitor address from the underlying connection.
Body-byte counts describe data yielded to the HTTP transport, not network acknowledgments, and interrupted responses keep their already-selected HTTP status.
Slow stdout can reduce admitted work, while broken stdout terminates serving rather than presenting silent log loss as normal operation.
There is no built-in log-file persistence, rotation or metric history to maintain.

## Alternatives considered

Automatically trusting header presence would let direct clients forge the logged address.
Walking arbitrary forwarding chains would require additional configuration and a broader proxy protocol than the selected requirement.
Logging when headers are created would misreport streamed-body sizes and lose the final completion outcome.
Dropping records from a full output queue would hide request activity from the operator.

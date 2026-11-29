#!/bin/sh
set -eu
test -n "${SAZANKA_INSTALL_VERSION:-}"
exec cargo test --locked --release --test installer -- --ignored

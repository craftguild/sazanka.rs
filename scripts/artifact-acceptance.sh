#!/bin/sh
set -eu
case "${CRAFTGUILD_PROFILE:-release}" in
  debug) set -- ;;
  release) set -- --release ;;
  *) exit 2 ;;
esac
exec cargo test --locked "$@" --test artifact -- --ignored

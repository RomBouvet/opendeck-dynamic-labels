#!/bin/sh
set -eu
cd "$(dirname "$0")"
if [ -f "$HOME/.cargo/env" ]; then
	. "$HOME/.cargo/env"
fi
cargo build --release
install -D -m 755 "${CARGO_TARGET_DIR:-target}/release/live-action" me.rb.liveaction.sdPlugin/bin/live-action

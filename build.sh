#!/bin/sh
set -eu
cd "$(dirname "$0")"
. "$HOME/.cargo/env"
cargo build --release
install -D -m 755 target/release/live-action me.rb.liveaction.sdPlugin/bin/live-action

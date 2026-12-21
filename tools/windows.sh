#!/usr/bin/env bash
# WSL cross-build using an already provisioned MSVC SDK.
set -euo pipefail
cd "$(dirname "$0")/.."
if (( $# > 1 )) || [[ $# == 1 && $1 != --install && $1 != --release ]]; then
    echo "Usage: bash tools/windows.sh [--install|--release]" >&2
    exit 2
fi
sdk="${VRCQ_WINSDK:-$HOME/.cache/cargo-xwin/xwin}"
export CARGO_TARGET_DIR=build/vrcq-target
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=lld-link
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static --remap-path-prefix=$HOME=source --remap-path-prefix=$PWD=vrcq -Lnative=$sdk/sdk/lib/um/x86_64 -Lnative=$sdk/sdk/lib/ucrt/x86_64 -Lnative=$sdk/crt/lib/x86_64"
cargo build --release --locked --offline --target x86_64-pc-windows-msvc
if [[ ${1:-} == --release ]]; then
    python3 tools/package.py --installer
    VRCQ_TEST_RELEASE="$PWD/build/vrcq" cargo test --locked --offline --bin vrcq update::tests::signed_distribution
else
    python3 tools/package.py
fi
# Allow a WSL MCP client to start the Windows stdio relay directly.
chmod +x build/vrcq/VRCQ.exe
if [[ ${1:-} == --install ]]; then
    bash tools/install-windows.sh
fi

#!/usr/bin/env bash
# WSL cross-build using an already provisioned MSVC SDK.
set -euo pipefail
cd "$(dirname "$0")/.."
if (( $# > 1 )) || [[ $# == 1 && $1 != --install && $1 != --archives && $1 != --release && $1 != --setup ]]; then
    echo "Usage: bash tools/windows.sh [--install|--archives|--release|--setup]" >&2
    exit 2
fi
sdk="${VRCQ_WINSDK:-$HOME/.cache/cargo-xwin/xwin}"
# Compile bundled SQLite against the same static CRT as the Windows app.
export CC_x86_64_pc_windows_msvc=clang-cl
export AR_x86_64_pc_windows_msvc=llvm-lib
export CFLAGS_x86_64_pc_windows_msvc="-imsvc$sdk/crt/include -imsvc$sdk/sdk/include/ucrt -imsvc$sdk/sdk/include/shared -imsvc$sdk/sdk/include/um"
export CARGO_TARGET_DIR=build/work/cargo
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=lld-link
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static --remap-path-prefix=$HOME=source --remap-path-prefix=$PWD=vrcq -Lnative=$sdk/sdk/lib/um/x86_64 -Lnative=$sdk/sdk/lib/ucrt/x86_64 -Lnative=$sdk/crt/lib/x86_64"
cargo build --release --locked --offline --target x86_64-pc-windows-msvc --bin vrcq
if [[ ${1:-} == --release ]]; then
    exec python3 tools/package.py --installer
elif [[ ${1:-} == --archives ]]; then
    exec python3 tools/package.py --archives
elif [[ ${1:-} == --setup ]]; then
    exec python3 tools/package.py --setup
fi
python3 tools/package.py
# Allow a WSL MCP client to start the Windows stdio relay directly.
chmod +x build/vrcq/VRCQ.exe
if [[ ${1:-} == --install ]]; then
    bash tools/install-windows.sh
fi

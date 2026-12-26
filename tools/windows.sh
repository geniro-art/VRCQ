#!/usr/bin/env bash
# WSL cross-build using an already provisioned MSVC SDK. The windows:* and
# release tasks in mise.toml provide the compiler and build the guide first.
set -euo pipefail
cd "$(dirname "$0")/.."
mode="${1:-}"
case "$#$mode" in
    0|1--install) package= ;;
    1--release) package=--installer ;;
    1--archives|1--setup|1--msix|1--store) package=$mode ;;
    *)
        echo "Usage: bash tools/windows.sh [--install|--archives|--release|--setup|--msix|--store]" >&2
        exit 2 ;;
esac
sdk="${VRCQ_WINSDK:-$HOME/.cache/cargo-xwin/xwin}"
# Compile bundled SQLite against the same static CRT as the Windows app.
export CC_x86_64_pc_windows_msvc=clang-cl
export AR_x86_64_pc_windows_msvc=llvm-lib
export CFLAGS_x86_64_pc_windows_msvc="-imsvc$sdk/crt/include -imsvc$sdk/sdk/include/ucrt -imsvc$sdk/sdk/include/shared -imsvc$sdk/sdk/include/um"
export CARGO_TARGET_DIR=build/work/cargo
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=lld-link
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static --remap-path-prefix=$HOME=source --remap-path-prefix=$PWD=vrcq -Lnative=$sdk/sdk/lib/um/x86_64 -Lnative=$sdk/sdk/lib/ucrt/x86_64 -Lnative=$sdk/crt/lib/x86_64"
cargo build --release --locked --offline --target x86_64-pc-windows-msvc --bin vrcq
if [[ -n $package ]]; then
    exec python3 tools/package.py "$package"
fi
python3 tools/package.py
# Allow a WSL MCP client to start the Windows stdio relay directly.
chmod +x build/vrcq/VRCQ.exe
if [[ $mode == --install ]]; then
    bash tools/install-windows.sh
fi

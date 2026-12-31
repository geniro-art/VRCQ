"""Build the window for the online installer and the uninstaller."""

import base64
import gzip
import json
import os
import subprocess
from pathlib import Path

import notices
from package import CARGO, ROOT, VERSION


def build() -> Path:
    if not __debug__:
        raise SystemExit("Enable Python assertions for packaging")
    text = json.dumps(
        [(ROOT / "LICENSE").read_text(encoding="utf-8"), notices.render()],
        ensure_ascii=False,
    ).encode()
    packed = base64.b64encode(gzip.compress(text, compresslevel=9, mtime=0))
    # A stable input lets Cargo reuse the installer when notices haven't changed.
    CARGO.mkdir(parents=True, exist_ok=True)
    licenses = CARGO / "installer-licenses.gz.b64"
    if not licenses.exists() or licenses.read_bytes() != packed:
        licenses.write_bytes(packed)

    subprocess.run(
        [
            "cargo",
            "build",
            "--profile",
            "installer",
            "--locked",
            "--offline",
            "--target",
            notices.TARGET,
            "--bin",
            "vrcq-installer",
        ],
        cwd=ROOT,
        env={**os.environ, "VRCQ_INSTALLER_LICENSES": str(licenses)},
        check=True,
    )
    exe = CARGO / notices.TARGET / "installer/vrcq-installer.exe"
    binary = exe.read_bytes()
    assert binary.startswith(b"MZ") and VERSION.encode("utf-16le") in binary
    assert (ROOT / "ui/dist/installer/index.js").read_bytes() in binary
    assert packed in binary and gzip.decompress(base64.b64decode(packed)) == text
    assert (ROOT / "ui/dist/app.js").read_bytes() not in binary
    assert all(str(p).encode() not in binary for p in (Path.home(), ROOT))
    return exe

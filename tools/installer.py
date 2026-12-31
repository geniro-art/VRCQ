"""Build the online installer and the per-user package it downloads."""

from __future__ import annotations

import base64
import json
import os
from pathlib import Path
import subprocess

TOOLS = Path(__file__).resolve().parent
REPOSITORY = (TOOLS / "updates.repo").read_text().strip()
PLATFORM = "windows-x86_64-nsis"
ONLINE = "VRCQ-Installer.exe"
SETUP = "VRCQ-Setup.exe"
EXECUTABLES = (ONLINE, SETUP)
MANIFEST = "latest.json"
ASSETS = [name for file in (*EXECUTABLES, MANIFEST) for name in (file, file + ".sig")]


def sign(path: Path, comment: str, key: Path) -> str:
    # The same prehashed minisign format and base64 wrapper as the Totex updater.
    raw = path.with_suffix(path.suffix + ".minisig")
    subprocess.run(
        ["minisign", "-Sq", "-s", key, "-m", path, "-t", comment, "-x", raw],
        check=True,
    )
    subprocess.run(
        ["minisign", "-Vq", "-p", TOOLS / "update.pub", "-m", path, "-x", raw],
        check=True,
    )
    signature = base64.b64encode(raw.read_bytes()).decode("ascii")
    path.with_suffix(path.suffix + ".sig").write_text(signature, encoding="ascii")
    raw.unlink()
    return signature


def compile(out: Path, version: str, icon: Path, window: Path) -> None:
    for name in EXECUTABLES:
        subprocess.run(
            [
                "makensis",
                "-V2",
                "-WX",
                f"-DVERSION={version}",
                "-DONLINE" if name == ONLINE else f"-DSOURCE={out}",
                f"-DOUTPUT={out / name}",
                f"-DICON={icon}",
                f"-DWINDOW={window}",
                TOOLS / "installer.nsi",
            ],
            check=True,
        )


def build(out: Path, version: str, icon: Path, window: Path) -> list[str]:
    key = Path(
        os.environ.get("VRCQ_SIGNING_KEY", "~/.config/vrcq/update.key")
    ).expanduser()
    if not key.is_file():
        raise SystemExit("Set VRCQ_SIGNING_KEY to the VRCQ release key file")
    compile(out, version, icon, window)
    sign(out / ONLINE, f"VRCQ {version} online installer", key)
    # Installed clients verify this exact filename and platform before /S /UPDATE.
    url = f"https://github.com/{REPOSITORY}/releases/download/v{version}/{SETUP}"
    signature = sign(out / SETUP, f"VRCQ {version} {PLATFORM}", key)
    manifest = {
        "version": version,
        "platforms": {PLATFORM: {"url": url, "signature": signature}},
    }
    (out / MANIFEST).write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    sign(out / MANIFEST, "VRCQ latest.json", key)
    return ASSETS

"""Build unsigned MSIX packages. The Store signs its own after certification."""

from __future__ import annotations

import base64
import hashlib
import json
from pathlib import Path
from string import Template
import struct
from xml.sax.saxutils import escape, quoteattr
import zipfile
import zlib

TOOLS = Path(__file__).resolve().parent
STAMP = (2026, 12, 20, 0, 0, 0)
BLOCK = 65536
ASSETS = {"Square44x44Logo": 44, "StoreLogo": 50, "Square150x150Logo": 150}
CONTENT_TYPES = {
    "exe": "application/x-msdownload",
    "json": "application/json",
    "md": "text/markdown",
    "png": "image/png",
    "txt": "text/plain",
    "xml": "application/vnd.ms-appx.manifest+xml",
}


def package_version(version: str) -> str:
    # The Store rejects a leading 0 and reserves the last number.
    major, minor, patch = map(int, version.split("."))
    return f"{major + 1}.{minor}.{patch}.0"


def png(rgba: bytes, size: int) -> bytes:
    assert len(rgba) == size * size * 4

    def chunk(kind, data):
        crc = zlib.crc32(kind + data)
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", crc)

    rows = b"".join(
        b"\0" + rgba[y * size * 4 : (y + 1) * size * 4] for y in range(size)
    )
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )


def block_map(files: dict[str, bytes]) -> bytes:
    lines = [
        '<?xml version="1.0" encoding="UTF-8" standalone="no"?>',
        '<BlockMap xmlns="http://schemas.microsoft.com/appx/2010/blockmap" '
        'HashMethod="http://www.w3.org/2001/04/xmlenc#sha256">',
    ]
    for name, data in files.items():
        path = quoteattr(name.replace("/", "\\"))
        # Entries are stored, so their local header is the fixed part and the name.
        header = 30 + len(name.encode())
        lines.append(f'<File Name={path} Size="{len(data)}" LfhSize="{header}">')
        for start in range(0, len(data), BLOCK):
            digest = hashlib.sha256(data[start : start + BLOCK]).digest()
            lines.append(f'<Block Hash="{base64.b64encode(digest).decode()}"/>')
        lines.append("</File>")
    lines.append("</BlockMap>")
    return "".join(lines).encode()


def content_types(files: dict[str, bytes]) -> bytes:
    used = sorted({name.rsplit(".", 1)[1].lower() for name in files})
    defaults = "".join(
        f'<Default Extension="{ext}" ContentType="{CONTENT_TYPES[ext]}"/>'
        for ext in used
    )
    return (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
        + defaults
        + '<Override PartName="/AppxBlockMap.xml" '
        'ContentType="application/vnd.ms-appx.blockmap+xml"/></Types>'
    ).encode()


def build(
    out: Path, edition: str, version: str, files: dict[str, Path], art: Path
) -> None:
    identity = json.loads((TOOLS / "msix.json").read_text(encoding="utf-8"))[edition]
    if identity is None:
        raise SystemExit(
            f'Fill in "{edition}" in tools/msix.json from Partner Center > Product identity'
        )
    data = {name: path.read_bytes() for name, path in sorted(files.items())}
    for name, size in ASSETS.items():
        data[f"Assets/{name}.png"] = png((art / f"logo-{size}.rgba").read_bytes(), size)
    values = {k: escape(v, {'"': "&quot;"}) for k, v in identity.items()}
    manifest = Template((TOOLS / "msix.xml").read_text(encoding="utf-8"))
    data["AppxManifest.xml"] = manifest.substitute(
        values, version=package_version(version)
    ).encode()
    assert all(name.isascii() and " " not in name for name in data)
    types = content_types(data)
    data["AppxBlockMap.xml"] = block_map(data)
    data["[Content_Types].xml"] = types
    with zipfile.ZipFile(out, "w", zipfile.ZIP_STORED) as archive:
        for name, content in data.items():
            archive.writestr(zipfile.ZipInfo(name, STAMP), content)
    with zipfile.ZipFile(out) as archive:
        assert archive.testzip() is None
    print("PASS", out.name, len(data), "files, unsigned")

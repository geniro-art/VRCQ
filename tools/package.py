"""Build the local desktop, an unsigned setup, archives or a signed release."""

from __future__ import annotations
from pathlib import Path
from io import BytesIO
from tempfile import TemporaryDirectory
import gzip
import hashlib
import json
import os
import re
import shutil
import tarfile
import zipfile
import tomllib
import subprocess
import sys

import installer
import msix
import notices

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
CARGO = BUILD / "work/cargo"
DESKTOP = BUILD / "vrcq"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"][
    "version"
]
RELEASE = BUILD / "release" / f"v{VERSION}"
ARCHIVES = BUILD / "archives" / f"v{VERSION}"
SETUP = BUILD / "setup"
MSIX = BUILD / "msix"
EXE = CARGO / notices.TARGET / "release/vrcq.exe"
PROFILES = ("Bloom.vrcq.json", "Longrun.vrcq.json")
DESKTOP_FILES = (
    "docs/Studio.md",
    "docs/MCP.md",
    "examples/Studio/bow.json",
    "examples/Studio/portrait.json",
)
EMOTES = ("VRCQ Emotes.prefab", "VRCQ Emotes.vrcq.json")


def validate_build():
    if not __debug__:
        raise SystemExit("Run packaging with Python assertions enabled")
    if not EXE.is_file():
        raise SystemExit("Build vrcq.exe first")
    data = EXE.read_bytes()
    assert data.startswith(b"MZ") and f'VRCQ {VERSION}"'.encode() in data, (
        "Rebuild the Windows executable"
    )
    assert VERSION.encode("utf-16le") in data, "Windows version resource is out of date"
    for path in (Path.home(), ROOT):
        assert (
            str(path).encode() not in data and str(path).encode("utf-16le") not in data
        )
    assert b"mscoree.dll" not in data.lower() and b"hostfxr.dll" not in data.lower()
    assert b"__VERSION__" not in data and b"/*CODE*/" not in data, "Invalid desktop UI"
    for path in (ROOT / "ui").glob("*.ts"):
        if path.name in ("preview.ts", "types.d.ts"):
            continue
        js = path.parent / "dist" / path.with_suffix(".js").name
        assert js.read_bytes() in data, f"Rebuild the desktop UI for {path.name}"
    for name in ("style.css", "osc-guide.svg"):
        assert (ROOT / "ui" / name).read_bytes() in data, (
            f"Rebuild the desktop UI for {name}"
        )


def unity_files(source, assets, *, license_meta=None):
    files = {}
    for name in assets:
        if not name.endswith("/"):
            files[name] = source / name
        meta = name.rstrip("/") + ".meta"
        files[meta] = source / meta
    if license_meta:
        files["LICENSE.txt"] = ROOT / "LICENSE"
        files["LICENSE.txt.meta"] = ROOT / "tools" / license_meta
    for path in files.values():
        assert path.is_file() and path.resolve() == path, (
            f"Missing or linked Unity file: {path}"
        )
    return files


def folder(guid):
    return f"""fileFormatVersion: 2
guid: {guid}
folderAsset: yes
DefaultImporter:
  externalObjects: {{}}
  userData:
  assetBundleName:
  assetBundleVariant:
""".encode()


def unitypackage(archive, files, prefix, guid):
    entries = {}

    def add(path, meta, data=None):
        match = re.search(rb"^guid: ([0-9a-f]{32})", meta, re.MULTILINE)
        assert match and path.startswith("Assets/VRCQ") and ".." not in path
        folder_id = match.group(1).decode()
        assert folder_id + "/pathname" not in entries
        entries[folder_id + "/asset.meta"] = meta
        entries[folder_id + "/pathname"] = path.encode()
        if data is not None:
            entries[folder_id + "/asset"] = data

    add(prefix, folder(guid))
    for key, meta in files.items():
        if key.endswith(".meta"):
            name = key.removesuffix(".meta")
            data = files[name].read_bytes() if name in files else None
            add(f"{prefix}/{name}", meta.read_bytes(), data)
    with (
        archive.open("wb") as out,
        gzip.GzipFile(filename="", fileobj=out, mode="wb", mtime=0) as gz,
        tarfile.open(fileobj=gz, mode="w") as tar,
    ):
        directories = {key.split("/")[0] for key in entries}
        for key in sorted(directories):
            info = tarfile.TarInfo(key)
            info.type, info.mode = tarfile.DIRTYPE, 0o755
            tar.addfile(info)
        for key, data in sorted(entries.items()):
            info = tarfile.TarInfo(key)
            info.size = len(data)
            tar.addfile(info, BytesIO(data))
    with tarfile.open(archive) as tar:
        assert {entry.name for entry in tar if entry.isdir()} == directories
        assert {
            entry.name: tar.extractfile(entry).read() for entry in tar if entry.isfile()
        } == entries
    print(
        "PASS",
        archive.name,
        sum(k.endswith("/pathname") for k in entries),
        "Unity assets",
    )


def zipped(archive, files):
    with zipfile.ZipFile(archive, "w") as out:
        for filename, original in sorted(files.items()):
            assert not filename.startswith("/") and ".." not in filename
            out.writestr(
                zipfile.ZipInfo(filename, msix.STAMP),
                original.read_bytes(),
                compress_type=zipfile.ZIP_DEFLATED,
                compresslevel=9,
            )
    with zipfile.ZipFile(archive) as z:
        assert z.testzip() is None and set(z.namelist()) == set(files)
        for key, path in files.items():
            assert z.read(key) == path.read_bytes()
    print("PASS", archive.name, len(files), "files")


def checksums(directory, names):
    lines = []
    for name in sorted(names):
        checksum = hashlib.sha256((directory / name).read_bytes()).hexdigest()
        lines.append(f"{checksum}  {name}\n")
    (directory / "SHA256SUMS").write_text(
        "".join(lines), encoding="ascii", newline="\n"
    )


def publish(stage, destination, names):
    # Only promote the verified files. Staging inputs disappear with the temporary directory.
    destination.mkdir(parents=True, exist_ok=True)
    extra = {p.name for p in destination.iterdir()} - set(names) - {"SHA256SUMS"}
    if extra:
        raise SystemExit(f"Unexpected files in {destination}: {sorted(extra)}")
    checksums(stage, names)
    for name in [*names, "SHA256SUMS"]:
        (stage / name).replace(destination / name)
    print(f"Ready: {destination.relative_to(ROOT)}")


def desktop_files(out):
    # Preserve running Windows instances mapped from an earlier WSL build.
    staged = out / "VRCQ.exe.new"
    shutil.copyfile(EXE, staged)
    staged.replace(out / "VRCQ.exe")
    shutil.copyfile(ROOT / "LICENSE", out / "LICENSE.txt")
    (out / "ThirdPartyNotices.txt").write_text(
        notices.render(), encoding="utf-8", newline="\n"
    )
    guide = (ROOT / "docs/Start.txt").read_text(encoding="utf-8")
    assert guide.startswith("VRCQ ")
    (out / "Start.txt").write_text(
        guide.replace("VRCQ", f"VRCQ {VERSION}", 1), encoding="utf-8", newline="\n"
    )
    for relative in DESKTOP_FILES:
        (out / relative).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / relative, out / relative)
    return {
        x: out / x
        for x in (
            "VRCQ.exe",
            "LICENSE.txt",
            "ThirdPartyNotices.txt",
            "Start.txt",
            *DESKTOP_FILES,
        )
    }


def desktop_profiles(out):
    (out / "Manifests").mkdir(exist_ok=True)
    profiles = {}
    for name in PROFILES:
        source = ROOT / "examples" / name
        manifest = json.loads(source.read_bytes())
        assert not manifest.get("avatar")
        assert manifest["requires"]
        if name == "Longrun.vrcq.json":
            assert manifest["bindings"]["LR_Desktop"]["pulses"]
        relative = "Manifests/" + name
        shutil.copyfile(source, out / relative)
        profiles[relative] = out / relative
    return profiles


def built_icon():
    # Select the icon used by this executable even with multiple Cargo profiles.
    binary = EXE.read_bytes()
    icons = (EXE.parent / "build").glob("vrcq-*/out/app.ico")
    return next(p for p in icons if p.read_bytes()[22:] in binary)


def setup_inputs():
    import window  # It shares the paths defined here.

    return built_icon(), window.build()


def package_archives(stage, signed):
    base = desktop_files(stage)
    profiles = desktop_profiles(stage)
    unitypackage(
        stage / "VRCQ-Emotes.unitypackage",
        unity_files(
            ROOT / "examples/Unity", EMOTES, license_meta="emotes-license.meta"
        ),
        "Assets/VRCQ-Emotes",
        "fac21b2d4c2b4fad8bfc8aa973034849",
    )
    zipped(stage / "VRCQ-Windows.zip", base)
    zipped(stage / "VRCQ.zip", {**base, **profiles})
    archives = [
        "VRCQ.zip",
        "VRCQ-Windows.zip",
        "VRCQ-Emotes.unitypackage",
    ]
    if signed:
        archives.extend(installer.build(stage, VERSION, *setup_inputs()))
        subprocess.run(
            [
                "cargo",
                "test",
                "--locked",
                "--offline",
                "--bin",
                "vrcq",
                "update::tests::signed_distribution",
            ],
            cwd=ROOT,
            env={**os.environ, "VRCQ_TEST_RELEASE": str(stage)},
            check=True,
        )
    publish(stage, RELEASE if signed else ARCHIVES, archives)


def package_msix(stage, edition):
    files = {**desktop_files(stage), **desktop_profiles(stage)}
    icon = built_icon()
    name = f"VRCQ-{edition}.msix"
    msix.build(stage / name, edition, VERSION, files, icon.parent)
    MSIX.mkdir(exist_ok=True)
    (stage / name).replace(MSIX / name)
    print(f"Ready: {(MSIX / name).relative_to(ROOT)} (unsigned)")


def package_desktop():
    DESKTOP.mkdir(parents=True, exist_ok=True)
    checksums(DESKTOP, [*desktop_files(DESKTOP), *desktop_profiles(DESKTOP)])
    print(f"Ready: {DESKTOP.relative_to(ROOT)}")


def package_setup(stage):
    desktop_files(stage)
    desktop_profiles(stage)
    installer.compile(stage, VERSION, *setup_inputs())
    SETUP.mkdir(exist_ok=True)
    (stage / installer.SETUP).replace(SETUP / installer.SETUP)
    print(f"Ready: {(SETUP / installer.SETUP).relative_to(ROOT)} (unsigned)")


# Each of these stages its files in a temporary directory.
OUTPUTS = {
    "--archives": lambda stage: package_archives(stage, signed=False),
    "--setup": package_setup,
    "--installer": lambda stage: package_archives(stage, signed=True),
    "--msix": lambda stage: package_msix(stage, "github"),
    "--store": lambda stage: package_msix(stage, "store"),
}


def main():
    args = sys.argv[1:]
    if len(args) > 1 or not OUTPUTS.keys() >= set(args):
        raise SystemExit(f"usage: package.py [{'|'.join(OUTPUTS)}]")
    validate_build()
    if not args:
        package_desktop()
        return
    with TemporaryDirectory(dir=BUILD / "work") as temp:
        OUTPUTS[args[0]](Path(temp))


if __name__ == "__main__":
    main()

"""Create independent desktop, Unity, VPM and example archives from explicit release inputs."""

from __future__ import annotations
from pathlib import Path
from io import BytesIO
from tempfile import TemporaryDirectory
import gzip
import hashlib
import json
import re
import shutil
import tarfile
import zipfile
import tomllib
import subprocess
import sys

import installer

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
OUT = BUILD / "vrcq"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"][
    "version"
]
RELEASE = BUILD / "release" / f"v{VERSION}"
BRIDGE = ROOT / "unity"
VPM = json.loads((BRIDGE / "package.json").read_bytes())
EXE = BUILD / "vrcq-target/x86_64-pc-windows-msvc/release/vrcq.exe"
STAMP = (2026, 12, 20, 0, 0, 0)
PROFILES = ("Bloom.vrcq.json", "Longrun.vrcq.json")
DESKTOP_FILES = (
    "docs/Studio.md",
    "docs/MCP.md",
    "examples/Studio/bow.json",
    "examples/Studio/portrait.json",
)
# Both Unity formats use this exact set, even when a local project adds files.
UNITY_ASSETS = (
    "Editor/",
    "Editor/VRCQ.Editor.asmdef",
    "Editor/VRCQAnimation.cs",
    "Editor/VRCQBundle.cs",
    "Editor/VRCQManifestInspector.cs",
    "Editor/VRCQUpload.cs",
    "README.md",
    "VRCQ.asmdef",
    "VRCQManifest.cs",
)
EMOTES = ("VRCQ Emotes.prefab", "VRCQ Emotes.vrcq.json")


def validate_build():
    if not __debug__:
        raise SystemExit("Run packaging with Python assertions enabled")
    assert VPM["name"] == "dev.vrcq.unity" and VPM["version"] == VERSION, (
        "VPM version mismatch"
    )
    dependencies = json.loads((ROOT / "unity-dependencies.json").read_bytes())
    pins = dependencies["dependencies"]
    assert all(pins.get(k) == v for k, v in VPM["dependencies"].items()), (
        "Unity dependency mismatch"
    )
    assert (
        VPM["vpmDependencies"]["com.vrchat.avatars"]
        == ">=" + pins["com.vrchat.avatars"]
    )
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


def unity_files(source, assets):
    files = {}
    for name in assets:
        if not name.endswith("/"):
            files[name] = source / name
        meta = name.rstrip("/") + ".meta"
        files[meta] = source / meta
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


def unitypackage(filename, files, prefix, guid):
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
        (OUT / filename).open("wb") as out,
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
    with tarfile.open(OUT / filename) as tar:
        assert {entry.name for entry in tar if entry.isdir()} == directories
        assert {
            entry.name: tar.extractfile(entry).read() for entry in tar if entry.isfile()
        } == entries
    print(
        "PASS", filename, sum(k.endswith("/pathname") for k in entries), "Unity assets"
    )


def zipped(name, files):
    with zipfile.ZipFile(OUT / name, "w") as out:
        for filename, original in sorted(files.items()):
            assert not filename.startswith("/") and ".." not in filename
            out.writestr(
                zipfile.ZipInfo(filename, STAMP),
                original.read_bytes(),
                compress_type=zipfile.ZIP_DEFLATED,
                compresslevel=9,
            )
    with zipfile.ZipFile(OUT / name) as z:
        assert z.testzip() is None and set(z.namelist()) == set(files)
        for key, path in files.items():
            assert z.read(key) == path.read_bytes()
    print("PASS", name, len(files), "files")


def checksums(directory, names):
    lines = []
    for name in sorted(names):
        checksum = hashlib.sha256((directory / name).read_bytes()).hexdigest()
        lines.append(f"{checksum}  {name}\n")
    (directory / "SHA256SUMS").write_text(
        "".join(lines), encoding="ascii", newline="\n"
    )


def release_files(names):
    # Only deliver the verified archives. Never copy the shared developer directory.
    RELEASE.mkdir(parents=True, exist_ok=True)
    extra = {p.name for p in RELEASE.iterdir()} - set(names) - {"SHA256SUMS"}
    if extra:
        raise SystemExit(f"Unexpected files in {RELEASE}: {sorted(extra)}")
    with TemporaryDirectory(dir=RELEASE.parent) as temp:
        stage = Path(temp)
        for name in names:
            shutil.copyfile(OUT / name, stage / name)
            assert (stage / name).read_bytes() == (OUT / name).read_bytes()
        checksums(stage, names)
        for name in [*names, "SHA256SUMS"]:
            (stage / name).replace(RELEASE / name)
    print(f"Ready: {RELEASE.relative_to(ROOT)}")


def desktop_files():
    # Preserve running Windows instances mapped from an earlier WSL build.
    staged = OUT / "VRCQ.exe.new"
    shutil.copyfile(EXE, staged)
    staged.replace(OUT / "VRCQ.exe")
    guide = (ROOT / "docs/Start.txt").read_text(encoding="utf-8")
    assert guide.startswith("VRCQ ")
    (OUT / "Start.txt").write_text(
        guide.replace("VRCQ", f"VRCQ {VERSION}", 1), encoding="utf-8", newline="\n"
    )
    for relative in DESKTOP_FILES:
        (OUT / relative).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / relative, OUT / relative)
    return {
        x: OUT / x
        for x in ("VRCQ.exe", "ThirdPartyNotices.txt", "Start.txt", *DESKTOP_FILES)
    }


def desktop_profiles():
    (OUT / "Manifests").mkdir(exist_ok=True)
    profiles = {}
    for name in PROFILES:
        source = ROOT / "examples" / name
        manifest = json.loads(source.read_bytes())
        assert not manifest.get("avatar")
        assert manifest["requires"]
        if name == "Longrun.vrcq.json":
            assert manifest["bindings"]["LR_Desktop"]["pulses"]
        relative = "Manifests/" + name
        shutil.copyfile(source, OUT / relative)
        shutil.copyfile(source, OUT / name)
        profiles[relative] = OUT / relative
    return profiles


def main():
    if sys.argv[1:] not in ([], ["--installer"]):
        raise SystemExit("usage: package.py [--installer]")
    validate_build()
    OUT.mkdir(parents=True, exist_ok=True)
    subprocess.run([sys.executable, ROOT / "tools/notices.py"], check=True)
    base = desktop_files()
    profiles = desktop_profiles()
    unity = unity_files(BRIDGE, UNITY_ASSETS)
    unitypackage(
        "VRCQ-Unity.unitypackage",
        unity,
        "Assets/VRCQ",
        "53744a5b5aaf4731b95854c5589fd42e",
    )
    unitypackage(
        "VRCQ-Emotes.unitypackage",
        unity_files(ROOT / "examples/Unity", EMOTES),
        "Assets/VRCQ-Emotes",
        "fac21b2d4c2b4fad8bfc8aa973034849",
    )
    vpm_name = f"{VPM['name']}-{VERSION}.zip"
    vpm = {**unity, **unity_files(BRIDGE, ("package.json",))}
    zipped(vpm_name, vpm)
    zipped("VRCQ-Windows.zip", base)
    local_package = {f"VPM/{VPM['name']}/{path}": p for path, p in vpm.items()}
    zipped("VRCQ.zip", {**base, **profiles, **local_package})
    archives = [
        "VRCQ.zip",
        "VRCQ-Windows.zip",
        "VRCQ-Unity.unitypackage",
        "VRCQ-Emotes.unitypackage",
        vpm_name,
    ]
    signed = "--installer" in sys.argv
    if signed:
        # Select the icon used by this executable even with multiple Cargo profiles.
        binary = EXE.read_bytes()
        icons = (EXE.parent / "build").glob("vrcq-*/out/app.ico")
        icon = next(p for p in icons if p.read_bytes()[22:] in binary)
        archives.extend(installer.build(OUT, VERSION, icon))
    checksums(OUT, [*archives, *base, *profiles, *PROFILES])
    if not signed and (RELEASE / installer.SETUP).exists():
        print(f"Local ZIPs: {OUT}. Kept existing signed release.")
    else:
        release_files(archives)


if __name__ == "__main__":
    main()

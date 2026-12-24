#!/usr/bin/env python3
"""Generate the Windows release notices for runtime crates and bundled icons."""

import hashlib
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "build/vrcq/ThirdPartyNotices.txt"
TARGET = "x86_64-pc-windows-msvc"
NOTICE = re.compile(
    r"^(?:licen[cs]e|unlicense|copying|copyright|notice|third[_ -]*party|authors|patents)",
    re.I,
)


def runtime_crates():
    raw = subprocess.check_output(
        [
            "cargo",
            "metadata",
            "--offline",
            "--locked",
            "--format-version=1",
            "--filter-platform",
            TARGET,
        ],
        cwd=ROOT,
    )
    metadata = json.loads(raw)
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    root = metadata["resolve"]["root"]
    pending, seen = [root], set()
    while pending:
        key = pending.pop()
        if key in seen:
            continue
        seen.add(key)
        crate = packages[key]
        if any("proc-macro" in t["kind"] for t in crate["targets"]):
            continue
        if key != root:
            yield crate
        for edge in nodes[key]["deps"]:
            if any(k["kind"] is None for k in edge["dep_kinds"]):
                pending.append(edge["pkg"])


def notices(crate):
    folder = Path(crate["manifest_path"]).parent
    files = {f for f in folder.iterdir() if f.is_file() and NOTICE.match(f.name)}
    if crate["license_file"]:
        files.add(folder / crate["license_file"])
    docs = {f.name: f.read_text(encoding="utf-8-sig") for f in sorted(files)}
    # The webview2-rs crate archives omit the repository's root LICENSE.
    if crate["name"] in ("webview2-com", "webview2-com-sys"):
        revision = json.loads((folder / ".cargo_vcs_info.json").read_bytes())["git"][
            "sha1"
        ]
        if revision != WEBVIEW_REV:
            raise ValueError("Review the updated webview2-rs license and SDK")
        docs[f"https://github.com/wravery/webview2-rs/blob/{revision}/LICENSE"] = (
            WEBVIEW_MIT
        )
        if crate["name"] == "webview2-com-sys":
            loader = folder / "x64/WebView2LoaderStatic.lib"
            if hashlib.sha256(loader.read_bytes()).hexdigest() != LOADER_SHA256:
                raise ValueError("WebView2LoaderStatic.lib differs from the pinned SDK")
            docs[f"{SDK} / LICENSE.txt"] = SDK_LICENSE
            docs[f"{SDK} / NOTICE.txt"] = SDK_NOTICE
    if not docs:
        raise ValueError(f"Missing license for {crate['name']} {crate['version']}")
    return docs


def render():
    crates = sorted(runtime_crates(), key=lambda c: (c["name"], c["version"]))
    texts = {}
    lines = [
        "VRCQ  •  Third-party notices for Windows x64",
        "",
        "Numbers in brackets refer to the original license texts below.",
        "",
    ]
    for crate in crates:
        name, version = crate["name"], crate["version"]
        lines.append(f"{name} {version}  |  {crate['license'] or 'See license file'}")
        lines.append(f"  https://crates.io/crates/{name}/{version}")
        authors = [a.partition("<")[0].strip() for a in crate["authors"]]
        if any(authors):
            lines.append("  " + ", ".join(filter(None, authors)))
        for filename, text in notices(crate).items():
            number = texts.setdefault(text.strip("\n"), len(texts) + 1)
            lines.append(f"  [{number}] {filename}")
        lines.append("")
    lines += [
        "Lucide icons  |  ISC and MIT",
        "https://github.com/lucide-icons/lucide/tree/9cb3934c3628dfe3fbb34bc4c12209b2cee3a49f",
        "",
        (ROOT / "ui/lucide-LICENSE.txt").read_text(encoding="utf-8"),
    ]
    for text, number in texts.items():
        lines += [f"[{number}] " + "=" * 64, "", text, ""]
    print(f"Notices — {len(crates)} runtime crates, {len(texts)} distinct texts")
    return "\n".join(lines)


# Supplemental texts copied from the pinned upstream sources so generation is offline.
WEBVIEW_REV = "b74dc5e2b394044bea5191052868ce7a106c202c"
SDK = "https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3650.58"
LOADER_SHA256 = "0659b741bde6348d4c4a6ec4ceb9af50e3d0048ed9cd3c8659bccbb61fde55ee"

WEBVIEW_MIT = """MIT License

Copyright (c) 2021 Bill Avery

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
"""

SDK_LICENSE = """Copyright (C) Microsoft Corporation. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * The name of Microsoft Corporation, or the names of its contributors
may not be used to endorse or promote products derived from this
software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
"""

SDK_NOTICE = """NOTICES AND INFORMATION
Do Not Translate or Localize

This software incorporates material from third parties. Microsoft makes certain
open source code available at https://3rdpartysource.microsoft.com, or you may
send a check or money order for US $5.00, including the product name, the open
source component name, and version number, to:

Source Code Compliance Team
Microsoft Corporation
One Microsoft Way
Redmond, WA 98052
USA

Notwithstanding any other terms, you may reverse engineer this software to the
extent required to debug changes to any libraries licensed under the GNU Lesser
General Public License.

----------------------------------------------------------------

Antlr3.Runtime 3.5.2-rc1 - BSD 3-Clause

[The "BSD license"]
Copyright (c) 2011 The ANTLR Project
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:

 1. Redistributions of source code must retain the above copyright
    notice, this list of conditions and the following disclaimer.
 2. Redistributions in binary form must reproduce the above copyright
    notice, this list of conditions and the following disclaimer in the
    documentation and/or other materials provided with the distribution.
 3. Neither the name of the copyright holder nor the names of its
    contributors may be used to endorse or promote products derived from
    this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE AUTHOR ``AS IS'' AND ANY EXPRESS OR
IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES
OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED.
IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY DIRECT, INDIRECT,
INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT
NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF
THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

---------------------------------------------------------

---------------------------------------------------------

StringTemplate4 4.0.9-rc1 - BSD 3-Clause

[The "BSD license"]
Copyright (c) 2011 The ANTLR Project
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:

 1. Redistributions of source code must retain the above copyright
    notice, this list of conditions and the following disclaimer.
 2. Redistributions in binary form must reproduce the above copyright
    notice, this list of conditions and the following disclaimer in the
    documentation and/or other materials provided with the distribution.
 3. Neither the name of the copyright holder nor the names of its
    contributors may be used to endorse or promote products derived from
    this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE AUTHOR ``AS IS'' AND ANY EXPRESS OR
IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES
OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED.
IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY DIRECT, INDIRECT,
INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT
NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF
THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

---------------------------------------------------------
"""


if __name__ == "__main__":
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    OUTPUT.write_text(render(), encoding="utf-8", newline="\n")

#!/usr/bin/env python3
"""Menulis THIRD_PARTY_NOTICES.md dari dependency yang ikut di binary rilis. Jalankan: pnpm notices"""
import json, pathlib, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGETS = ("aarch64-apple-darwin", "x86_64-pc-windows-msvc", "aarch64-linux-android")
PREFIXES = ("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE")
# Dipakai hanya kalau paketnya tidak menyertakan file lisensi sendiri.
MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""
BSD3 = """Redistribution and use in source and binary forms, with or without modification, are permitted provided that the
following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following
   disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following
   disclaimer in the documentation and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products
   derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES,
INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF
THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE."""
# Ikut lewat crate webview2-com-sys (WebView2LoaderStatic), yang hanya mencantumkan lisensi MIT miliknya sendiri.
# Sumber: https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3650.58/License
WEBVIEW2 = """Copyright (C) Microsoft Corporation. All rights reserved.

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
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE."""


def run(*cmd):
    return json.loads(subprocess.run(cmd, cwd=ROOT, check=True, capture_output=True, text=True).stdout)


def texts(folder):
    found = sorted(p for p in pathlib.Path(folder).iterdir() if p.is_file() and p.name.upper().startswith(PREFIXES))
    return [p.read_text(errors="replace").replace("\r\n", "\n").strip() for p in found]


# Font dan data di dalam crate yang lisensinya tidak ada di akar paket.
ASSETS = (
    ("hayro-font", "assets/LICENSE_FOXIT", "Font pengganti Foxit untuk membaca PDF"),
    ("hayro-cmap", "assets/LICENSE.txt", "CMap Adobe untuk membaca PDF"),
    ("hayro-interpret", "assets/CGATS_LICENSE.txt", "Profil warna ICC untuk membaca PDF"),
)


def rust_packages():
    used, packages = set(), {}
    for target in TARGETS:  # gabungan semua target; satu file yang sama ikut di semua installer
        meta = run("cargo", "metadata", "--offline", "--format-version", "1", "--filter-platform", target)
        packages.update((p["id"], p) for p in meta["packages"])
        nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
        seen, todo = set(), list(meta["workspace_members"])
        while todo:  # hanya dependency biasa; dev dan build tidak ikut di binary
            current = todo.pop()
            if current not in seen:
                seen.add(current)
                todo += [d["pkg"] for d in nodes[current]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
        used |= seen - set(meta["workspace_members"])
    for i in used:
        p = packages[i]
        folder = pathlib.Path(p["manifest_path"]).parent
        yield (p["name"], p["version"], p["license"], p["authors"], texts(folder), folder)


def assets(rust):
    folders = {name: folder for name, *_, folder in rust}
    for name, path, title in ASSETS:
        if name not in folders:
            sys.exit(f"{name} tidak lagi dipakai: perbarui ASSETS di skrip ini")
        yield title, (folders[name] / path).read_text(errors="replace").replace("\r\n", "\n").strip()
    yield "Noto Sans Regular, font untuk membuat PDF", (ROOT / "crates/core/assets/OFL.txt").read_text().strip()


def npm_packages():
    for group in run("pnpm", "--filter", "@convertergue/client", "licenses", "list", "--prod", "--json").values():
        for p in group:
            for version, path in zip(p["versions"], p["paths"]):
                yield (p["name"], version, p["license"], [p.get("author") or ""], texts(path), path)
    # Tailwind hanya devDependency, tapi CSS dasarnya ikut di app.
    path = (ROOT / "apps/client/node_modules/tailwindcss").resolve()
    info = json.loads((path / "package.json").read_text())
    yield ("tailwindcss", info["version"], info["license"], [], texts(path), path)


def main():
    rust, npm = sorted(rust_packages()), sorted(npm_packages())
    groups, fallback, mpl = {}, [], []
    standard = {}
    for name, version, license, _, found, _ in rust:
        for text in found:
            if "Mozilla Public License Version 2.0" in text:
                standard["MPL-2.0"] = text
    standard["Apache-2.0"] = (ROOT / "LICENSE").read_text().strip()
    for name, version, license, authors, found, _ in rust + npm:
        label = f"{name} {version}"
        if "MPL-2.0" in license:
            mpl.append((name, version))
        if not found:
            owners = ", ".join(a for a in authors if a) or f"penulis {name}"
            if "Apache-2.0" in license:
                text = standard["Apache-2.0"]
            elif license == "MPL-2.0":
                text = standard["MPL-2.0"]
            elif license == "MIT":
                text = f"Copyright (c) {owners}\n\n{MIT}"
            elif license == "BSD-3-Clause":
                text = f"Copyright (c) {owners}\n\n{BSD3}"
            else:
                sys.exit(f"{label}: tidak ada file lisensi dan tidak ada teks cadangan untuk {license}")
            found = [text]
            fallback.append(label)
        for text in found:
            groups.setdefault(text, set()).add(label)

    out = [
        "# Lisensi pihak ketiga",
        "",
        "ConverterGue berlisensi Apache-2.0 (lihat `LICENSE`). Binary-nya memuat komponen berikut, masing-masing dengan",
        f"lisensinya sendiri. Dibuat oleh `scripts/notices.py`; jangan diedit tangan. Daftar ini gabungan untuk target",
        f"{', '.join(TARGETS)}, jadi sebagian komponen hanya ikut di sebagian target.",
        "Kalau sebuah komponen menawarkan beberapa lisensi (\"A OR B\"), pilih salah satu yang teksnya disertakan.",
        "",
        "Juga ikut di binary: pustaka standar Rust (MIT atau Apache-2.0) dan SQLite (public domain).",
        "FFmpeg tidak dibagikan bersama app.",
        "",
        "## Source komponen MPL-2.0",
        "",
        "Komponen berikut dipakai tanpa diubah. Source-nya tersedia di:",
        "",
        *[f"- {n} {v}: https://crates.io/api/v1/crates/{n}/{v}/download" for n, v in sorted(mpl)],
        "",
    ]
    for title, items in (("Crate Rust", rust), ("Paket JavaScript", npm)):
        out += [f"## {title} ({len(items)})", "", "| Komponen | Versi | Lisensi |", "| --- | --- | --- |"]
        out += [f"| {n} | {v} | {l} |" for n, v, l, *_ in items] + [""]
    if fallback:
        out += [
            "## Paket tanpa file lisensi",
            "",
            "Untuk paket ini dipakai teks baku lisensinya, dengan nama penulis dari metadata paket: "
            + ", ".join(sorted(fallback)) + ".",
            "",
        ]
    sdk = next(version for name, version, *_ in rust if name == "webview2-com-sys")
    if sdk != "0.39.1":
        sys.exit(f"webview2-com-sys {sdk}: cek versi SDK WebView2 dan teks lisensinya, lalu perbarui skrip ini")
    out += [
        "## Khusus Windows",
        "",
        "Installer Windows dibuat dengan NSIS (lisensi zlib/libpng; modul kompresi LZMA di bawah CPL 1.0 dengan",
        "pengecualian yang mengizinkan linking, https://nsis.sourceforge.io/License) dan plugin nsis-tauri-utils",
        "(MIT atau Apache-2.0, https://github.com/tauri-apps/nsis-tauri-utils).",
        "",
        "App Windows memuat WebView2 Loader dari Microsoft WebView2 SDK:",
        "",
        "~~~~",
        WEBVIEW2,
        "~~~~",
        "",
    ]
    # Diambil dari `./gradlew app:dependencies --configuration universalReleaseRuntimeClasspath`; semua POM-nya
    # menyatakan Apache-2.0 (listenablefuture mewarisinya dari Guava). Perbarui kalau dependency Android berubah.
    libs = (ROOT / "scripts/android-libs.txt").read_text().split()
    out += [
        "## Khusus Android",
        "",
        "`.apk` juga memuat pustaka berikut (AndroidX, Kotlin, Material Components, dan lainnya), semuanya berlisensi",
        "Apache-2.0 (teksnya sama dengan `LICENSE`):",
        "",
        *[f"- {lib}" for lib in libs],
        "",
    ]
    out += ["## Font dan data di dalam binary", ""]
    for title, text in assets(rust):
        out += [f"### {title}", "", "~~~~", text, "~~~~", ""]
    out += ["## Teks lisensi", ""]
    for text, users in sorted(groups.items(), key=lambda g: sorted(g[1])):
        fence = "~~~~"
        out += [f"### {', '.join(sorted(users))}", "", fence, text, fence, ""]
    (ROOT / "THIRD_PARTY_NOTICES.md").write_text("\n".join(out))
    print(f"{len(rust)} crate, {len(npm)} paket npm, {len(groups)} teks, {len(fallback)} tanpa file, MPL: {len(mpl)}")


if __name__ == "__main__":
    main()

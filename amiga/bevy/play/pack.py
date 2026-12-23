"""Makes a folder to copy to an Amiga: the program, what it reads, how to start it and where everything comes from.

    python pack.py <what cargo built for the Amiga: .../m68k-amigaos/release> <program> <assets, the fetched ones too>
                   <data, with walks.bin> <licences of Rust: .../share/doc/rust> <new folder>

The program holds the names of the source files for its error messages. Those of the building PC's own folders are painted over
here, letter for letter, so that nothing in the program moves.
"""

import hashlib
import json
import re
import shutil
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

# Sounds, and models only the desktop game draws.
LEFT_OUT = {".ogg", ".wav", ".glb"}
# A folder of the PC up to where the name begins to say something: a crate, or Rust's own library.
OWN = re.compile(rb"[A-Za-z]:[\\/](?:[\w.+~-]+[\\/])*?(?:registry[\\/]src[\\/][\w.-]+[\\/]|(?=library[\\/])|(?=crates[\\/])|(?=amiga[\\/]bevy))")
ANY = re.compile(rb"(?<![A-Za-z])[A-Za-z]:(?:\\+|/)[\w.-]{3,}[\\/]|[\\/]Users[\\/]|[\\/]home[\\/]\w", re.I)


def licences(built, rust, root):
    """What of others is in the program, and the notices to pass on with it."""
    there = {re.sub(r"(^lib)|(-[0-9a-f]{16})?\.d$", "", p.name).replace("-", "_") for p in built.rglob("*.d")}
    meta = subprocess.run(["cargo", "metadata", "--offline", "--format-version", "1"], cwd=root / "amiga", capture_output=True, check=True)
    names, texts = [], defaultdict(list)
    for path in sorted((rust / "licenses").iterdir()):
        if path.stem in ("MIT", "Apache-2.0", "Unicode-3.0"):
            texts[path.read_text("utf-8").strip()].append("Rust's standard library")
    for p in sorted(json.loads(meta.stdout)["packages"], key=lambda p: (p["name"], p["version"])):
        # Our own have the licences beside this file.
        if p["name"].replace("-", "_") not in there or not p["source"]:
            continue
        name, folder = f'{p["name"]} {p["version"]}', Path(p["manifest_path"]).parent
        found = [f for f in sorted(folder.iterdir()) if f.is_file() and re.match(r"(un)?licen[cs]e|copying|copyright|notice", f.name, re.I)]
        for f in found:
            texts[f.read_text("utf-8", "replace").replace("\r", "").strip()].append(name)
        names.append(f'{name}: {p["license"]}, {p["repository"]}' + ("" if found else " (its package holds no text of the licence)"))
    head = "The program contains software of others. This file names it and holds the notices its licences\nask for. Pass it on with the program.\n\n"
    head += "Rust's standard library: MIT OR Apache-2.0, https://github.com/rust-lang/rust\n" + "\n".join(names)
    line = "\n\n" + "=" * 78 + "\n"
    print(f"{len(names)} crates of others, {len(texts)} texts of licences")
    return head + "".join(f'{line}{", ".join(dict.fromkeys(who))}{line}{text}' for text, who in texts.items()) + "\n"


def main(built, program, assets, data, rust, out):
    root = Path(__file__).resolve().parents[3]
    play = Path(__file__).resolve().parent
    out.mkdir(parents=True)

    code = program.read_bytes()
    clean = OWN.sub(lambda m: b"." + b"/" * (len(m[0]) - 1), code)
    left = {m[0] for m in ANY.finditer(clean)}
    if left or len(clean) != len(code):
        sys.exit(f"names of folders are left: {sorted(left)[:9]}")
    (out / "oc-amiga-play").write_bytes(clean)
    print(f"program: {len(clean)} bytes, sha256 {hashlib.sha256(clean).hexdigest()}, {len(OWN.findall(code))} names of folders painted over")

    skip = lambda _, names: [n for n in names if Path(n).suffix in LEFT_OUT]
    shutil.copytree(assets, out / "assets", ignore=skip)
    (out / "data").mkdir()
    for name in ("city.oca", "walks.bin"):
        shutil.copyfile(data / name, out / "data" / name)
    shutil.copyfile(play / "START.txt", out / "START.txt")
    for name in ("LICENSE-MIT", "LICENSE-APACHE", "PROVENANCE.md"):
        shutil.copyfile(root / name, out / name)

    (out / "LICENCES.txt").write_text(licences(built, rust, root), "utf-8", newline="\n")

    for path in out.rglob("*"):
        if path.is_file() and path.suffix != ".bin" and (found := ANY.search(path.read_bytes())):
            sys.exit(f"{path.relative_to(out)} names a folder: {found[0]}")
    files = sorted(p for p in out.rglob("*") if p.is_file())
    sums = [f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.relative_to(out).as_posix()}\n" for p in files]
    (out / "CHECKSUMS.txt").write_text("".join(sums), newline="\n")
    print(f"{len(files)} files, {sum(p.stat().st_size for p in files) / 1e6:.1f} MB")


main(*map(Path, sys.argv[1:]))

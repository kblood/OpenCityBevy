"""Makes a folder to copy to an Amiga: the program, what it reads, how to start it and where everything comes from.

    python pack.py <program> <assets, the fetched ones too> <data, with walks.bin> <new folder>

The program holds the names of the source files for its error messages. Those of the building PC's own folders are painted over
here, letter for letter, so that nothing in the program moves.
"""

import hashlib
import re
import shutil
import sys
from pathlib import Path

# Sounds, and models only the desktop game draws.
LEFT_OUT = {".ogg", ".wav", ".glb"}
# A folder of the PC up to where the name begins to say something: a crate, or Rust's own library.
OWN = re.compile(rb"[A-Za-z]:[\\/](?:[\w.+~-]+[\\/])*?(?:registry[\\/]src[\\/][\w.-]+[\\/]|(?=library[\\/])|(?=crates[\\/])|(?=amiga[\\/]bevy))")
ANY = re.compile(rb"(?<![A-Za-z])[A-Za-z]:\\+[\w.-]+\\|(?<![A-Za-z])[A-Za-z]:/+(?:Users|Devstuff)\b|[\\/]Users[\\/]|[\\/]home[\\/]\w", re.I)


def main(program, assets, data, out):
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

    for path in out.rglob("*"):
        if path.is_file() and path.suffix != ".bin" and (found := ANY.search(path.read_bytes())):
            sys.exit(f"{path.relative_to(out)} names a folder: {found[0]}")
    files = [p for p in out.rglob("*") if p.is_file()]
    print(f"{len(files)} files, {sum(p.stat().st_size for p in files) / 1e6:.1f} MB")


main(*map(Path, sys.argv[1:]))

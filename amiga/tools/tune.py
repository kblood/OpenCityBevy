"""Links the game for BigMig once more: what takes the time is made fast, all the rest small.

The whole program made small is a third smaller, but its drawing takes a third longer; and few functions take nearly all of the
time. Which ones was measured on the machine with pcsample.c:

    python tune.py hot  <map of the program> <pcs.txt> <hot.txt>
    python tune.py link <all.bc> <hot.txt> <out> [jobs]      with the folder of LLVM's opt in AMIGA_LLVM_BIN, the 68k GCC in
                                                             AMIGA_GCC and rust-amiga's linker in AMIGA_LD

A function is known by its name without the numbers a build gives it, so that the list outlives changes."""
import bisect, collections, os, re, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HOT = 300
DRAWING = re.compile(r"15oc_amiga_render|9oc_minigl|6oc_hud(4view|6canvas|8city_map)|13oc_amiga_play(4draw|5paint|6gather|6lively)")
LOW = getattr(subprocess, "BELOW_NORMAL_PRIORITY_CLASS", 0)
# rust-amiga's own flags for GCC.
FLAGS = """-m68040 -mhard-float -ffreestanding -fwrapv -fno-strict-aliasing -fno-delete-null-pointer-checks -fno-math-errno
-ffp-contract=off -fno-finite-loops -fno-stack-protector -fno-tree-loop-distribute-patterns -fno-auto-inc-dec -fno-caller-saves
-fomit-frame-pointer -ffunction-sections -fdata-sections -fno-common -w""".split()


def plain(name):
    name = re.sub(r"Cs[0-9A-Za-z]{5,13}_", "", name.removeprefix("ir2c.").removeprefix("f_").replace(".", "_"))
    # Of the blocks of functions of a type Rust gives the number, which another block before it changes.
    name = re.sub(r"(?<=[Nn][Cv][MX])s[0-9A-Za-z]*_|(?<=v[MX])s[0-9A-Za-z]*_", "", name)
    return re.sub(r"(_llvm_\d+|_\d+|_(part|isra|constprop|cold)_\d+)+$", "", name)


def hot(map_file, samples, out):
    at, names, hunk = [], [], -1
    for line in open(map_file, encoding="utf8", errors="replace"):
        if line.startswith("hunk"):
            hunk += 1
        elif hunk == 0 and len(q := line.split(None, 2)) == 3:
            at.append(int(q[0], 16)), names.append(plain(q[2].strip()))
    count = collections.Counter()
    for line in open(samples):
        if line[0] != "#":
            place, inside, callers = line.split()
            # A place is 16 bytes; a function may begin within.
            count[names[bisect.bisect_right(at, int(place, 16) + 15) - 1]] += int(inside) + int(callers)
    best = count.most_common(HOT)
    print(f"{len(best)} functions, {100 * sum(n for _, n in best) / count.total():.0f} % of the samples")
    Path(out).write_text("".join(f"{name}\n" for name, _ in best), "utf8", newline="\n")


def run(*args, ok=True, env=None, **more):
    r = subprocess.run([str(a) for a in args], capture_output=True, text=True, creationflags=LOW, env=env, **more)
    if ok and r.returncode:
        sys.exit(f"{args[0]}: {r.stderr[-900:]}")
    return r


def link(bitcode, hot_file, out, jobs):
    llvm, gcc, ld = Path(os.environ["AMIGA_LLVM_BIN"]), os.environ["AMIGA_GCC"], os.environ["AMIGA_LD"]
    begun, names = time.time(), {plain(n) for n in Path(hot_file).read_text("utf8").split()}
    fast = lambda name: plain(name) in names or DRAWING.search(name)
    tell = lambda what: print(f"{time.time() - begun:5.0f} s  {what}", flush=True)
    work = Path(f"{out}.tune")
    work.mkdir(exist_ok=True)

    functions = [l.split()[-1] for l in run(llvm / "llvm-nm", "--defined-only", bitcode).stdout.splitlines() if re.search(r" [tTwW] ", l)]
    small = [f for f in functions if not fast(f)]
    (work / "small.csv").write_text("".join(f"{f},optsize\n" for f in small), "utf8", newline="\n")
    # The linker adds its own setting for the heap again. The one of the first link stays, but unseen from outside: these are
    # patterns for every other name, for a list of all names would be gone through once for each of them.
    own = "amiga_heap_lists"
    others = [p for i, c in enumerate(own) for p in (own[:i], f"{own[:i]}[^{c}]*") if p] + [f"{own}?*"]
    run(llvm / "opt", "-passes=forceattrs,internalize", f"-forceattrs-csv-path={work / 'small.csv'}",
        f"-internalize-public-api-list={','.join(others)}", bitcode, "-o", work / "tuned.bc")
    tell(f"{len(small)} functions small, {len(functions) - len(small)} fast")

    # The linker only makes the C here: the first thing that is no GCC stops it.
    first = run(ld, work / "tuned.bc", "-o", work / "c", "--cpu=68040", "--f32=stored", "--opt=O2", "--save-temps", ok=False,
                env=dict(os.environ, AMIGA_GCC=str(llvm / "llvm-nm")))
    text = work / "c.link" / "all.c"
    if not text.exists():
        sys.exit(first.stderr[-900:])
    code, made = text.read_text("utf8"), 0
    parts = 1 + max(int(n) for n in re.findall(r"^#if IR2C_PART == (\d+)", code, re.M))

    def mark(m):
        nonlocal made
        if not fast(m[2]):
            return m[0]
        made += 1
        return f'__attribute__((optimize("O2"))) {m[0]}'
    code = re.sub(r'^((?!static|extern|typedef)[\w *]*?\b(f_\w+)\([^;{]*\)) __asm__\("', mark, code, flags=re.M)
    (work / "tuned.c").write_text(code, "utf8", newline="\n")
    tell(f"the C is made, {made} functions of it fast, {parts} parts")

    def part(i):
        run(gcc, f"-DIR2C_PART={i}", *FLAGS, "-Os", "-c", work / "tuned.c", "-o", work / f"part{i}.o")
        return work / f"part{i}.o"
    with ThreadPoolExecutor(jobs) as pool:
        objects = list(pool.map(part, range(parts)))
    tell("translated")
    run(ld, "--cpu=68040", "--f32=stored", "--save-temps", "-o", out, *objects)
    tell(f"{Path(out).stat().st_size} bytes")


if __name__ == "__main__":
    what, *rest = sys.argv[1:] or [""]
    if what == "hot" and len(rest) == 3:
        hot(*rest)
    elif what == "link" and len(rest) in (3, 4):
        link(*rest[:3], int(rest[3]) if len(rest) == 4 else 3)
    else:
        sys.exit(__doc__)

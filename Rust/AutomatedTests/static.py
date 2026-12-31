#!/usr/bin/env python3
"""static.py -- check macos-sys's records and constants against C.

    static.py TOOLCHAIN TARGET...      TARGET: 68k, ppc or carbon

For every record macos-sys has: its size and the offset of every
field. For every constant: its value. The same list is compiled as C
(Retro68's GCC with Multiverse.h) and as Rust (macos-sys) for the
target, both to assembly; the numbers are read back and compared.
Nothing has to run on a Mac.

Exit status 0 when all match. Scratch files go to $APITEST_OUT
(default ./apitest-out). APITEST_SELFTEST=1 adds one check that must
fail (sizeof Rect off by one), to show that a mismatch is caught.
"""
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SYS = os.path.join(HERE, "..", "macos-sys")
sys.path.insert(0, SYS)
import gen  # noqa: E402

TARGETS = {
    # name: (gcc, C flags, rust target, rust flags)
    "68k": ("m68k-apple-macos-gcc", [], "m68k-unknown-none-elf", ""),
    "ppc": ("powerpc-apple-macos-gcc", [],
            os.path.join(HERE, "..", "targets", "powerpc-apple-macos.json"), ""),
    "carbon": ("powerpc-apple-macos-gcc", ["-DTARGET_API_MAC_CARBON=1"],
               os.path.join(HERE, "..", "targets", "powerpc-apple-macos.json"),
               "--cfg macos_carbon"),
}


def rust_items(path):
    """Records with fields and constants in generated.rs, with the
    cfg each one has (None, "carbon" or "classic")."""
    recs, consts = set(), {}
    for line in open(path):
        m = re.match(r"^pub (?:struct|union) (\w+) \{$", line)
        if m:
            recs.add(m.group(1))
        m = re.match(r"^pub const (\w+): (\w+) =", line)
        if m:
            consts[m.group(1)] = m.group(2)
    return recs, consts


def leaves(d, name, ms, cpath, rpath, out):
    """(C path, Rust path) of every plain field, nested ones included."""
    for i, m in enumerate(ms or []):
        if "common" in m:
            leaves(d, name, d.commons.get(m["common"], []), cpath, rpath, out)
            continue
        n = m.get("name")
        rn = gen.ident(n or "u%d" % i)
        cp = cpath + ([n] if n else [])
        rp = rpath + [rn]
        for kind in ("union", "struct"):
            if kind in m:
                leaves(d, name, m[kind], cp, rp, out)
                break
        else:
            if cp:
                out.append((".".join(cp), ".".join(rp)))


def checks(d, recs, consts):
    """-> [(label, C expression, Rust expression)]"""
    res = []
    for name, r in sorted(d.records.items()):
        if name not in recs or not r["members"]:
            continue
        res.append(("sizeof %s" % name, "sizeof(%s)" % name,
                    "core::mem::size_of::<%s>()" % name))
        fs = []
        leaves(d, name, r["members"], [], [], fs)
        for c, rs in fs:
            res.append(("offsetof %s.%s" % (name, c),
                        "__builtin_offsetof(%s, %s)" % (name, c),
                        "core::mem::offset_of!(%s, %s)" % (name, rs)))
    for name in sorted(consts):
        res.append(("const %s" % name, "(unsigned long)(%s)" % name, "%s" % name))
    return res


def write_c(path, items, cflags_extra):
    with open(path, "w") as f:
        f.write("#include \"Multiverse.h\"\n#include <stddef.h>\n")
        f.write("const unsigned long apitest_vals[] = {\n")
        for label, c, r in items:
            f.write("    %s, /* %s */\n" % (c, label))
        f.write("};\n")


def write_rust(crate, items):
    os.makedirs(os.path.join(crate, "src"), exist_ok=True)
    with open(os.path.join(crate, "Cargo.toml"), "w") as f:
        f.write('[package]\nname = "apitest-static"\nversion = "0.1.0"\nedition = "2021"\n\n'
                '[lib]\ncrate-type = ["staticlib"]\npath = "src/lib.rs"\n\n'
                '[dependencies]\nmacos-sys = { path = "%s" }\n\n'
                '[profile.release]\npanic = "abort"\n'
                '[lints.rust]\nunexpected_cfgs = { level = "allow" }\n' % os.path.abspath(SYS))
    with open(os.path.join(crate, "src", "lib.rs"), "w") as f:
        f.write("#![no_std]\n#![allow(unused_imports)]\nuse macos_sys::*;\n"
                "#[panic_handler]\nfn panic(_: &core::panic::PanicInfo) -> ! { loop {} }\n")
        f.write("#[no_mangle]\n#[used]\npub static APITEST_VALS: [u32; %d] = [\n" % len(items))
        for label, c, r in items:
            f.write("    (%s) as u32, // %s\n" % (r, label))
        f.write("];\n")


ESC = {"n": 10, "t": 9, "b": 8, "f": 12, "r": 13, "v": 11, "a": 7,
       "\\": 92, '"': 34, "'": 39}


def ascii_bytes(lit):
    """The bytes of an assembler string literal (without the quotes)."""
    out, i = bytearray(), 0
    while i < len(lit):
        c = lit[i]
        if c != "\\":
            out.append(ord(c))
            i += 1
            continue
        m = re.match(r"[0-7]{1,3}", lit[i + 1:])
        if m:
            out.append(int(m.group(0), 8) & 0xFF)
            i += 1 + len(m.group(0))
        elif lit[i + 1] == "x":
            m = re.match(r"[0-9a-fA-F]{1,2}", lit[i + 2:])
            out.append(int(m.group(0), 16))
            i += 2 + len(m.group(0))
        else:
            out.append(ESC[lit[i + 1]])
            i += 2
    return bytes(out)


def asm_longs(text, symbol):
    """The 32-bit (big-endian) values of the array SYMBOL in an
    assembly listing, whatever directives hold its bytes."""
    data, on = bytearray(), False
    sizes = {"byte": 1, "short": 2, "2byte": 2, "long": 4, "4byte": 4, "int": 4}
    for line in text.splitlines():
        t = line.strip()
        if re.match(r"^_?%s(\[\w+\])?:" % symbol, t) or \
                re.match(r"^\.csect\s+%s\[\w+\]" % symbol, t):   # XCOFF
            on = True
            continue
        if not on:
            continue
        m = re.match(r"^\.(byte|short|2byte|long|4byte|int)\s+(.*)$", t)
        m2 = re.match(r"^\.vbyte\s+(\d+),\s*(.*)$", t)
        if m or m2:
            n, vals = (sizes[m.group(1)], m.group(2)) if m else (int(m2.group(1)), m2.group(2))
            # AIX assembly writes bytes in octal (0012) or as
            # characters ('4); a ',' character holds a comma.
            for v in re.findall(r"'.|-?\w+", vals):
                if v.startswith("'"):
                    x = ord(v[1])
                else:
                    x = int(v, 8) if re.match(r"^-?0[0-7]+$", v) else int(v, 0)
                data += (x & ((1 << 8 * n) - 1)).to_bytes(n, "big")
            continue
        m = re.match(r'^\.(ascii|asciz|string)\s+"(.*)"$', t)
        if m:
            data += ascii_bytes(m.group(2))
            if m.group(1) != "ascii":
                data.append(0)
            continue
        m = re.match(r"^\.(?:zero|space|skip)\s+(\d+)", t)
        if m:
            data += bytes(int(m.group(1)))
            continue
        if t.endswith(":") or t.startswith((".size", ".section", ".text", ".data", ".csect", ".toc", ".type")):
            if data:
                break
    return [int.from_bytes(data[i:i + 4], "big") for i in range(0, len(data) - 3, 4)]


def c_errors(gcc, flags, src):
    """Names the C side does not have (Carbon leaves some out)."""
    p = subprocess.run([gcc, "-fsyntax-only", *flags, src],
                       capture_output=True, text=True)
    bad = set()
    for m in re.finditer(r"'(\w+)' undeclared|unknown type name '(\w+)'|"
                         r"'(\w+)' has no member named '(\w+)'|"
                         r"invalid use of undefined type '(?:struct|union) (\w+)'",
                         p.stderr.replace("\u2018", "'").replace("\u2019", "'")):
        bad |= {g for g in m.groups() if g}
    return p.returncode, bad, p.stderr


def run(tc, target, outdir):
    gccname, cflags, rtarget, rflags = TARGETS[target]
    gcc = os.path.join(tc, "bin", gccname)
    inc = os.path.join(tc, "multiversal", "CIncludes")
    flags = ["-I", inc, "-w", *cflags]
    d = gen.Defs()
    d.load(os.path.join(HERE, "..", "..", "multiversal"))
    recs, consts = rust_items(os.path.join(SYS, "src", "generated.rs"))
    items = checks(d, recs, consts)
    if os.environ.get("APITEST_SELFTEST"):
        # One check that must fail, to show the checker can.
        items.append(("selftest sizeof Rect", "sizeof(Rect)",
                      "core::mem::size_of::<Rect>() + 1"))
    work = os.path.join(outdir, target)
    os.makedirs(work, exist_ok=True)
    csrc = os.path.join(work, "vals.c")
    skipped = []
    for _ in range(20):
        write_c(csrc, items, cflags)
        rc, bad, err = c_errors(gcc, flags, csrc)
        if rc == 0:
            break
        if not bad:
            sys.exit("C side does not build:\n" + err[:3000])
        keep = [i for i in items if not any(re.search(r"\b%s\b" % re.escape(b), i[1]) for b in bad)]
        skipped += [i[0] for i in items if i not in keep]
        items = keep
    write_c(csrc, items, cflags)
    casm = subprocess.run([gcc, "-S", "-O0", "-o", "-", *flags, csrc],
                          check=True, capture_output=True, text=True).stdout
    cvals = asm_longs(casm, "apitest_vals")

    crate = os.path.join(work, "rust")
    write_rust(crate, items)
    env = dict(os.environ, CARGO_TARGET_DIR=os.path.join(work, "target"),
               RUSTFLAGS=rflags)
    p = subprocess.run(["cargo", "+nightly", "rustc", "--release", "--target", rtarget,
                        "-Zbuild-std=core", "-Zjson-target-spec", "--",
                        "--emit", "asm"], cwd=crate, env=env,
                       capture_output=True, text=True)
    if p.returncode:
        errs = [l for l in p.stderr.splitlines() if l.startswith(("error", "  -->"))]
        sys.exit("Rust side does not build:\n" + "\n".join(errs[:60]))
    tname = os.path.splitext(os.path.basename(rtarget))[0]
    asm = []
    for top, dirs, files in os.walk(os.path.join(work, "target", tname, "release")):
        asm += [os.path.join(top, f) for f in files
                if f.startswith("apitest_static") and f.endswith(".s")]
    asm.sort(key=os.path.getmtime)
    rvals = asm_longs(open(asm[-1]).read(), "APITEST_VALS")

    if len(cvals) != len(items) or len(rvals) != len(items):
        sys.exit("%s: read %d C and %d Rust values for %d checks"
                 % (target, len(cvals), len(rvals), len(items)))
    bad = [(l, c, r) for (l, _, _), c, r in zip(items, cvals, rvals) if c != r]
    with open(os.path.join(work, "report.txt"), "w") as f:
        for l, c, r in bad:
            f.write("MISMATCH %s: C %d, Rust %d\n" % (l, c, r))
        for l in skipped:
            f.write("not in C: %s\n" % l)
    nrec = sum(1 for i in items if i[0].startswith("sizeof"))
    print("%s: %d checks (%d records, %d fields, %d constants): %d mismatches, %d not in C"
          % (target, len(items), nrec,
             sum(1 for i in items if i[0].startswith("offsetof")),
             sum(1 for i in items if i[0].startswith("const")), len(bad), len(skipped)))
    for l, c, r in bad[:40]:
        print("  MISMATCH %s: C %d, Rust %d" % (l, c, r))
    return not bad


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    tc = sys.argv[1]
    outdir = os.environ.get("APITEST_OUT", "apitest-out")
    ok = all([run(tc, t, outdir) for t in sys.argv[2:]])
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""gen.py -- make the macos-sys Rust bindings and their C glue.

    gen.py MULTIVERSAL_DIR MULTIVERSE_H OUT_DIR [LIBINTERFACE.a...]

MULTIVERSAL_DIR  Retro68's multiversal/ (the YAML API definitions)
MULTIVERSE_H     the Multiverse.h that make-multiverse.rb wrote
                 (toolchain/multiversal/CIncludes/Multiverse.h)
OUT_DIR          gets src/generated.rs and glue/toolbox.c
LIBINTERFACE.a   Pascal routines that are not traps (Gestalt, FSRead,
                 Eject...) are bound when every library given has them;
                 give the free and Apple libInterface.a (NM= picks nm)

Types, constants and low-memory globals come from the YAML. The calls
come from the trap prototypes in Multiverse.h, so every variant and
dispatcher call the C headers have is here too.

Each call goes through a small C function (glue/toolbox.c) built by
Retro68's GCC: the trap itself, Pascal calling and register traps stay
with the C headers. Only 32-bit values cross between Rust and the
glue: integers as long, records by pointer, results in D0.
"""
import glob
import os
import re
import subprocess
import sys

import yaml

PRIM = {
    "int8_t": "i8", "uint8_t": "u8", "int16_t": "i16", "uint16_t": "u16",
    "int32_t": "i32", "uint32_t": "u32", "int64_t": "i64", "uint64_t": "u64",
    "char": "i8", "signed char": "i8", "unsigned char": "u8",
    "short": "i16", "unsigned short": "u16",
    "int": "i32", "unsigned": "u32", "unsigned int": "u32",
    "long": "i32", "unsigned long": "u32",
    "long long": "i64", "unsigned long long": "u64",
    "bool": "u8", "size_t": "u32",
}
FLOAT = {"float", "double", "long double", "Float32", "Float64",
         "double_t", "float_t"}
WIDE = {"i64", "u64"}
KEYWORDS = set("""as break const continue crate else enum extern false fn for
if impl in let loop match mod move mut pub ref return self Self static struct
super trait true type unsafe use where while async await dyn abstract become
box do final macro override priv typeof unsized virtual yield try gen union
""".split())


def ident(n):
    return n + "_" if n in KEYWORDS else n


class Defs:
    def __init__(self):
        self.typedefs = {}      # name -> C type string
        self.records = {}       # name -> dict(kind, members, size, align)
        self.funptrs = set()
        self.enums = []         # (name, value expr)
        self.enum_types = set()
        self.lowmem = []        # (name, address, type)
        self.commons = {}

    def load(self, d):
        for f in sorted(glob.glob(os.path.join(d, "defs", "*.yaml"))):
            for e in yaml.safe_load(open(f)) or []:
                if str(e.get("only-for", "")).lower() == "executor":
                    continue
                if str(e.get("api", "")).lower() == "carbon":
                    continue            # the classic form is the one we use
                kind = [k for k in e if k not in ("only-for", "not-for", "api")][0]
                v = e[kind]
                if kind == "typedef":
                    self.typedefs[v["name"]] = v["type"]
                elif kind in ("struct", "union"):
                    if v.get("name"):
                        self.records[v["name"]] = dict(kind=kind, members=v.get("members"),
                                                       size=v.get("size"), align=v.get("align"))
                elif kind == "funptr":
                    self.funptrs.add(v["name"])
                elif kind == "enum":
                    if v.get("name"):
                        self.enum_types.add(v["name"])
                    for x in v.get("values") or []:
                        if "value" in x:
                            self.enums.append((x["name"], x["value"]))
                elif kind == "lowmem":
                    self.lowmem.append((v["name"], v["address"], v["type"]))
                elif kind == "common":
                    self.commons[v["name"]] = v["members"]


def parse_type(t):
    """'const Rect*' -> (base 'Rect', const, ptrs 1, arrays [])"""
    t = t.strip()
    arrays = [int(x, 0) if re.match(r"^(0x)?[0-9a-fA-F]+$", x) else x
              for x in re.findall(r"\[([^\]]*)\]", t)]
    t = re.sub(r"\[[^\]]*\]", "", t).strip()
    ptrs = t.count("*")
    t = t.replace("*", " ")
    words = t.split()
    const = "const" in words
    words = [w for w in words if w not in ("const", "volatile", "struct", "union", "enum")]
    return " ".join(words), const, ptrs, arrays


class Gen:
    def __init__(self, defs):
        self.d = defs
        self.out = []
        self.nested = []
        self.ok_types = {}
        self.call_api = {}      # call name -> where it can be used (see ALL)

    # --- what a type name finally is ------------------------------------
    def resolve(self, base, seen=()):
        """-> ('prim', rust) | ('ptr',) | ('rec', name) | ('array',) |
        ('float',) | ('void',) | None"""
        if base == "void":
            return ("void",)
        if base in PRIM:
            return ("prim", PRIM[base])
        if base in FLOAT:
            return ("float",)
        if base in self.d.funptrs or base == "ProcPtr":
            return ("ptr",)
        if base in self.d.enum_types:
            return ("prim", "i32")
        if base in self.d.records:
            return ("rec", base)
        if base in self.d.typedefs and base not in seen:
            b, c, p, a = parse_type(self.d.typedefs[base])
            if p:
                return ("ptr",)
            if a:
                return ("array",)
            return self.resolve(b, seen + (base,))
        return None

    def known(self, base):
        return base == "void" or self.resolve(base) is not None

    def rust_type(self, t):
        base, const, ptrs, arrays = parse_type(t)
        if base == "void" and ptrs:
            r = "c_void"
        elif base in PRIM:
            r = PRIM[base]
        elif base in ("float", "Float32"):
            r = "f32"
        elif base in ("double", "Float64", "double_t"):
            r = "f64"
        elif self.known(base):
            r = base
        else:
            return None
        if self.resolve(base) == ("float",) and not ptrs and r not in ("f32", "f64"):
            return None
        for i in range(ptrs):
            r = ("*const " if const and i == 0 else "*mut ") + r
        for n in reversed(arrays):
            if not isinstance(n, int):
                return None
            r = "[%s; %d]" % (r, n)
        return r

    # --- types ------------------------------------------------------------
    def members(self, owner, ms):
        res = []
        for i, m in enumerate(ms or []):
            if "common" in m:
                res += self.members(owner, self.d.commons.get(m["common"], []))
                continue
            name = ident(m.get("name") or "u%d" % i)
            for kind in ("union", "struct"):
                if kind in m:
                    sub = "%s_%s" % (owner, name.rstrip("_"))
                    self.nested.append((sub, kind, m[kind]))
                    res.append((name, sub))
                    break
            else:
                rt = self.rust_type(m["type"])
                if rt is None:
                    return None
                res.append((name, rt))
        return res

    def record(self, name, kind, ms, size, align):
        fields = self.members(name, ms)
        o = self.out
        if fields is None or not ms:
            n = size or 0
            o.append("#[repr(C)]\n#[derive(Copy, Clone)]\npub struct %s { _opaque: [u8; %d] }\n" % (name, n))
            return
        # 68k records never align past 2 bytes (GCC's Mac layout); Rust
        # aligns 64-bit fields to 4. "power" records are PowerPC ones.
        rep = "C" if align == "power" else "C, packed(2)"
        o.append("#[repr(%s)]\n#[derive(Copy, Clone)]\npub %s %s {" % (rep, kind, name))
        for f, t in fields:
            o.append("    pub %s: %s," % (f, t))
        o.append("}")
        if size and align != "power":
            o.append("const _: () = assert!(core::mem::size_of::<%s>() == %d);" % (name, size))
        o.append("")

    def types(self):
        o = self.out
        o.append("// ---- types ----\n")
        for name, t in sorted(self.d.typedefs.items()):
            base, const, ptrs, arrays = parse_type(t)
            if name in self.d.records or name in PRIM:
                continue
            if name == base and not ptrs and not arrays:
                continue
            if name in self.d.funptrs:
                continue
            rt = self.rust_type(t)
            if rt is None:
                rt = "c_void" if not ptrs else None
                if rt is None:
                    continue
            if self.resolve(base) == ("float",) and not ptrs:
                continue
            o.append("pub type %s = %s;" % (name, rt))
        for name in sorted(self.d.funptrs | {"ProcPtr"}):
            if name not in self.d.typedefs:
                o.append("pub type %s = *const c_void;  // a Pascal routine" % name)
        for name in sorted(self.d.enum_types):
            if name not in self.d.typedefs and name not in self.d.records:
                o.append("pub type %s = i32;" % name)
        o.append("")
        for name, r in sorted(self.d.records.items()):
            self.record(name, r["kind"], r["members"], r["size"], r["align"])
        while self.nested:
            name, kind, ms = self.nested.pop(0)
            self.record(name, kind, ms, None, None)

    # --- constants ----------------------------------------------------------
    def consts(self, taken):
        o = self.out
        o.append("// ---- constants ----\n")
        vals = {}
        for name, v in self.d.enums:
            s = str(v).strip()
            m = re.match(r"""^["']*'(.{4})'["']*$""", s)
            if m:
                b = m.group(1).encode("latin-1")
                if len(b) == 4:
                    vals[name] = ("u32", int.from_bytes(b, "big"))
                continue
            expr = re.sub(r"\b(0x[0-9a-fA-F]+|\d+)[uUlL]+\b", r"\1", s)
            if not re.match(r"^[\w\s<>|&+\-*()~x]+$", expr):
                continue
            try:
                val = eval(expr, {"__builtins__": {}}, {k: x[1] for k, x in vals.items()})
            except Exception:
                continue
            if isinstance(val, int):
                vals[name] = ("i32", val)
        for name, (t, val) in vals.items():
            if name in taken:
                continue
            if t == "i32":
                if not -2**31 <= val < 2**32:
                    continue
                if val >= 2**31:
                    val -= 2**32
            o.append("pub const %s: %s = %d;" % (name, t, val))
        o.append("")

    # --- low memory ---------------------------------------------------------
    def lowmem(self, taken):
        o = self.out
        o.append("// ---- low-memory globals ----\n")
        for name, addr, t in self.d.lowmem:
            rt = self.rust_type(t)
            if rt is None:
                continue
            a = addr if isinstance(addr, int) else int(str(addr), 0)
            g, s = "LMGet" + name, "LMSet" + name
            # Carbon has no low memory to read: CarbonLib's LMGet calls
            # (when the header has them) are bound as calls instead.
            if {"m68k", "ppc"} <= self.call_api.get(g, set()) or \
                    {"m68k", "ppc"} <= self.call_api.get(s, set()):
                continue
            cl = "#[cfg(not(macos_carbon))] "
            if rt.startswith("["):
                o.append(cl + "#[inline] pub fn LM%sAddr() -> *mut %s { 0x%X as *mut %s }" % (name, rt, a, rt))
                continue
            o.append(cl + "#[inline] pub unsafe fn %s() -> %s { core::ptr::read_volatile(0x%X as *const %s) }"
                     % (g, rt, a, rt))
            o.append(cl + "#[inline] pub unsafe fn %s(v: %s) { core::ptr::write_volatile(0x%X as *mut %s, v) }"
                     % (s, rt, a, rt))
        o.append("")


PROTO = re.compile(r"^pascal\s+(.+?)\s*\b(\w+)\s*\((.*)\)\s*M68K_INLINE\((.*)\)\s*;\s*$")


QUALIFIERS = {"", "const", "unsigned", "signed", "const unsigned", "volatile",
              "struct", "const struct"}


def parse_args(s):
    s = s.strip()
    if s in ("", "void"):
        return []
    res = []
    for i, a in enumerate(s.split(",")):
        a = a.strip()
        m = re.match(r"^(.*?)(\w+)\s*((?:\[[^\]]*\])*)$", a)
        rest = m.group(1).strip() if m else ""
        if not m or a.endswith("*") or rest in QUALIFIERS:
            res.append((a, "a%d" % i))      # no parameter name given
        else:
            res.append((rest + m.group(3), m.group(2)))
    return res


PLAIN = re.compile(r"^pascal\s+(.+?)\s*\b(\w+)\s*\((.*)\)\s*;\s*$")


def lib_routines(libs):
    """Pascal routines (upper-case symbols) defined in every library."""
    nm = os.environ.get("NM", "m68k-apple-macos-nm")
    found = None
    for lib in libs:
        out = subprocess.run([nm, "-g", "--defined-only", lib], check=True,
                             capture_output=True, text=True).stdout
        names = {f[2] for f in (l.split() for l in out.splitlines())
                 if len(f) == 3 and f[1] == "T"}
        found = names if found is None else found & names
    return found or set()


def cfm_routines(libs):
    """Routines every given PowerPC stub library (or directory of
    them) exports (their transition vectors): libCarbonLib.a, or the
    classic libraries, from the free and the Apple set, so a program
    links with either."""
    nm = os.environ.get("PPC_NM", "powerpc-apple-macos-nm")
    found = None
    for lib in libs:
        # A directory: every classic library in it (InterfaceLib,
        # DragLib, ObjectSupportLib...), not the Carbon ones.
        files = [lib] if not os.path.isdir(lib) else sorted(
            f for f in glob.glob(os.path.join(lib, "lib*.a"))
            if not os.path.basename(f).startswith("libCarbon"))
        names = set()
        for f in files:
            out = subprocess.run([nm, "-g", "--defined-only", f], check=True,
                                 capture_output=True, text=True,
                                 errors="replace").stdout
            names |= {x[2] for x in (l.split() for l in out.splitlines())
                      if len(x) == 3 and x[1] == "D"}
        found = names if found is None else found & names
    return found or set()


IFCARBON = re.compile(r"^#\s*if\s+(!?)\s*TARGET_API_MAC_CARBON\s*$")
DEFINE = re.compile(r"^#\s*define\s+(\w+)\(")


def header_regions(header):
    """Each line of the header with the API it is in: None (both),
    "classic" (#if !TARGET_API_MAC_CARBON) or "carbon"."""
    stack = []
    for line in open(header, encoding="latin-1"):
        t = line.strip()
        m = IFCARBON.match(t)
        if m:
            stack.append("classic" if m.group(1) else "carbon")
        elif re.match(r"^#\s*if", t):
            stack.append(None)
        elif re.match(r"^#\s*else", t) and stack and stack[-1]:
            stack[-1] = "carbon" if stack[-1] == "classic" else "classic"
        elif re.match(r"^#\s*elif", t) and stack:
            stack[-1] = None
        elif re.match(r"^#\s*endif", t) and stack:
            stack.pop()
        api = next((a for a in reversed(stack) if a), None)
        yield line, api


def header_protos(header, lib=frozenset(), carbon=frozenset(), ppc=frozenset()):
    """Trap prototypes, and the Pascal routines that are not traps but
    are in libInterface (lib: their upper-case names), such as Gestalt,
    FSRead or Eject. With carbon and ppc (the names CarbonLib and
    InterfaceLib export), each call also says where it can be used: a
    frozenset of "m68k", "ppc" (classic PowerPC) and "carbon"."""
    lines = list(header_regions(header))
    # A call that classic has as a macro and Carbon as a routine
    # (SetPortWindowPort, GetWindowPortBounds...) works in both.
    macros = {m.group(1) for l, a in lines if a == "classic"
              for m in [DEFINE.match(l.strip())] if m}
    for line, api in lines:
        m = PROTO.match(line) or PLAIN.match(line)
        if not m:
            continue
        name = m.group(2)
        where = set()
        if api != "carbon" and (m.re is PROTO or name.upper() in lib):
            where.add("m68k")
        if api != "carbon" and name in ppc:
            where.add("ppc")
        if api == "carbon" and name in macros:
            where |= {"m68k", "ppc"}
        if api != "classic" and name in carbon:
            where.add("carbon")
        if not carbon and not ppc:
            if "m68k" in where:
                yield m.group(1), name, m.group(3)
        elif where:
            yield m.group(1), name, m.group(3), frozenset(where)


def calls(g, header, lib=frozenset(), carbon=frozenset(), ppc=frozenset()):
    return calls_from(g, header_protos(header, lib, carbon, ppc))


# Where a call can be used -> Rust cfg and C condition (None: everywhere).
ALL = frozenset({"m68k", "ppc", "carbon"})
RUST_WHERE = {"m68k": 'target_arch = "m68k"',
              "ppc": 'all(target_arch = "powerpc", not(macos_carbon))',
              "carbon": "macos_carbon"}
C_WHERE = {"m68k": "TARGET_CPU_68K",
           "ppc": "(TARGET_CPU_PPC && !TARGET_API_MAC_CARBON)",
           "carbon": "TARGET_API_MAC_CARBON"}


def where_cfg(where):
    if where == ALL:
        return None, None
    if where == {"m68k", "ppc"}:
        r, c = "not(macos_carbon)", "!TARGET_API_MAC_CARBON"
    elif where == {"ppc", "carbon"}:
        r, c = 'target_arch = "powerpc"', "TARGET_CPU_PPC"
    elif len(where) == 1:
        (w,) = where
        r, c = RUST_WHERE[w], C_WHERE[w]
    else:
        ws = sorted(where)
        r = "any(%s)" % ", ".join(RUST_WHERE[w] for w in ws)
        c = " || ".join(C_WHERE[w] for w in ws)
    return "#[cfg(%s)] " % r, "#if %s\n" % c


def calls_from(g, protos):
    """protos: (return type, name, argument text[, where]) -> names, rust, glue, skipped"""
    rust, glue, names, skipped = [], [], set(), []
    for p in protos:
        ret, name, argstr = p[:3]
        where = p[3] if len(p) > 3 else ALL
        if name in names or "..." in argstr or "(*" in argstr:
            continue
        args = parse_args(argstr)
        if args is None:
            skipped.append(name)
            continue
        r = make_call(g, name, ret.strip(), args)
        if r is None:
            skipped.append(name)
            continue
        names.add(name)
        g.call_api[name] = where
        (rfn, ext), c = r
        rc, cc = where_cfg(where)
        if rc:
            rfn, ext = rc + rfn, "    " + rc + ext.lstrip()
            c = cc + c + "#endif\n"
        rust.append((rfn, ext))
        glue.append(c)
    return names, rust, glue, skipped


def classify(g, t):
    base, const, ptrs, arrays = parse_type(t)
    if ptrs or arrays:
        rt = g.rust_type(t) if not arrays else None
        if arrays:  # an array parameter is a pointer in C
            el = g.rust_type(re.sub(r"\[[^\]]*\]", "", t, count=1))
            if el is None:
                return None
            return ("ptr", "*mut " + el)
        return None if rt is None else ("ptr", rt)
    r = g.resolve(base)
    if r is None or r == ("float",):
        return None
    if r == ("void",):
        return ("void", "()")
    if r[0] == "ptr":
        return ("ptr", base)
    if r[0] == "array":
        b, c, p, a = parse_type(g.d.typedefs[base])
        el = g.rust_type(b)
        return None if el is None else ("ptr", "*mut " + el)
    if r[0] == "prim":
        if r[1] in WIDE:
            return ("rec", base if base not in PRIM else r[1])
        return ("int", base if base not in PRIM else r[1])
    if r[0] == "rec":
        return ("rec", base)
    return None


def make_call(g, name, ret, args):
    rk = classify(g, ret)
    if rk is None:
        return None
    cparams, ccall, rparams, rext, rcall = [], [], [], [], []
    seen = set()
    for i, (t, n) in enumerate(args):
        k = classify(g, t)
        if k is None or k[0] == "void":
            return None
        given = n
        n = "a%d" % i
        rn = n if re.match(r"^a\d+$", given) else ident(given)
        if rn in seen or rn in ("mrt", "out"):
            rn = n
        elif rn in g.value_names:           # a constant or call of that name
            rn += "_"
        seen.add(rn)
        if k[0] == "int":
            cparams.append("long %s" % n)
            ccall.append("(%s)%s" % (t, n))
            rparams.append("%s: %s" % (rn, k[1]))
            rext.append("%s: i32" % n)
            rcall.append("%s as i32" % rn)
        elif k[0] == "ptr":
            ct = re.sub(r"\[[^\]]*\]", "*", t, count=1) if "[" in t else t
            cparams.append("%s %s" % (ct, n))
            ccall.append(n)
            rparams.append("%s: %s" % (rn, k[1]))
            rext.append("%s: %s" % (n, k[1]))
            rcall.append(rn)
        else:  # a record (or 64-bit value) by value: by pointer here
            ct = t.replace("const ", "").strip()
            cparams.append("const %s *%s" % (ct, n))
            ccall.append("*%s" % n)
            rparams.append("%s: %s" % (rn, k[1]))
            rext.append("%s: *const %s" % (n, k[1]))
            rcall.append("&%s" % rn)
    call = "%s(%s)" % (name, ", ".join(ccall))
    gname = "mrt_" + name
    if rk[0] == "void":
        cret, body, rret = "void", "    %s;" % call, ""
        rbody = "mrt::%s(%s)" % (gname, ", ".join(rcall))
        rextret = ""
    elif rk[0] == "int":
        cret, body = "long", "    return (long)%s;" % call
        rret = " -> %s" % rk[1]
        rextret = " -> i32"
        rbody = "mrt::%s(%s) as %s" % (gname, ", ".join(rcall), rk[1])
    elif rk[0] == "ptr":
        cret, body = "long", "    return (long)%s;" % call
        rret = " -> %s" % rk[1]
        rextret = " -> i32"
        rbody = "mrt::%s(%s) as u32 as usize as %s" % (gname, ", ".join(rcall), rk[1])
    else:  # record result: through an out pointer
        cparams.append("%s *out" % ret)
        cret, body = "void", "    *out = %s;" % call
        rret = " -> %s" % rk[1]
        rextret = ""
        rext.append("out: *mut %s" % rk[1])
        rbody = ("let mut out = core::mem::MaybeUninit::<%s>::uninit(); "
                 "mrt::%s(%s); out.assume_init()"
                 % (rk[1], gname, ", ".join(rcall + ["out.as_mut_ptr()"])))
    c = "%s %s(%s)\n{\n%s\n}\n" % (cret, gname, ", ".join(cparams) or "void", body)
    ext = "    pub fn %s(%s)%s;" % (gname, ", ".join(rext), rextret)
    r = ("#[inline] pub unsafe fn %s(%s)%s { %s }" % (name, ", ".join(rparams), rret, rbody), ext)
    return r, c


CBTYPE = re.compile(r"^typedef\s+pascal\s+(.+?)\s*\(\s*\*\s*(\w+)\s*\)\s*\((.*)\)\s*;")


def callbacks(g, header):
    """Pascal callback types -> (rust lines, extern lines, C glue).

    For each type the glue has a Pascal routine (the trampoline) that
    calls a C-convention function in a slot; the Rust setter fills the
    slot and returns the trampoline, which is what the Toolbox gets.
    One function per type at a time."""
    def protos():
        for line in open(header, encoding="latin-1"):
            m = CBTYPE.match(line.strip())
            if m:
                yield m.group(1).strip(), m.group(2), m.group(3)
    return callbacks_from(g, protos())


def callbacks_from(g, protos):
    rust, ext, glue, done = [], [], [], set()
    for ret, name, argstr in protos:
        if name in done or "..." in argstr:
            continue
        args = parse_args(argstr)
        rk = classify(g, ret)
        if args is None or rk is None:
            continue
        cpar, cfwd, slotpar, rpar = [], [], [], []
        bad = False
        for i, (t, n) in enumerate(args):
            k = classify(g, t)
            if k is None or k[0] == "void":
                bad = True
                break
            a = "a%d" % i
            if k[0] == "int":
                cpar.append("%s %s" % (t, a)); cfwd.append("(long)" + a)
                slotpar.append("long"); rpar.append("%s: i32" % a)
            elif k[0] == "ptr":
                ct = re.sub(r"\[[^\]]*\]", "*", t, count=1) if "[" in t else t
                cpar.append("%s %s" % (ct, a)); cfwd.append(a)
                slotpar.append(ct); rpar.append("%s: %s" % (a, k[1]))
            else:
                ct = t.replace("const ", "").strip()
                cpar.append("%s %s" % (ct, a)); cfwd.append("&" + a)
                slotpar.append("const %s *" % ct); rpar.append("%s: *const %s" % (a, k[1]))
        if bad or rk[0] == "rec":
            continue
        done.add(name)
        call = "mrt_cb_%s(%s)" % (name, ", ".join(cfwd))
        if rk[0] == "void":
            sret, body, rret = "void", "    %s;" % call, ""
        else:
            sret, body, rret = "long", "    return (%s)%s;" % (ret, call), " -> i32"
        # On PowerPC (CFM) the Toolbox wants a routine descriptor, not a
        # bare code pointer: it would run that as 68k code. New<X>UPP
        # makes one; it is made once and kept.
        base = name[:-len("ProcPtr")] if name.endswith("ProcPtr") else name
        glue.append("static %s (*mrt_cb_%s)(%s);\n"
                    "static pascal %s mrt_tramp_%s(%s)\n{\n%s\n}\n"
                    "long mrt_cbset_%s(%s (*f)(%s))\n{\n    mrt_cb_%s = f;\n"
                    "#if TARGET_RT_MAC_CFM && (TARGET_API_MAC_CARBON || defined(New%sUPP))\n"
                    "    static void *upp;\n"
                    "    if (!upp) upp = (void *)New%sUPP(mrt_tramp_%s);\n"
                    "    return (long)upp;\n"
                    "#else\n"
                    "    return (long)mrt_tramp_%s;\n"
                    "#endif\n}\n"
                    % (sret, name, ", ".join(slotpar) or "void",
                       ret, name, ", ".join(cpar) or "void", body,
                       name, sret, ", ".join(slotpar) or "void", name,
                       base, base, name, name))
        fn = "%sFn" % name
        if not g.known(name):
            rust.append("pub type %s = ProcPtr;  // a Pascal routine" % name)
        rust.append("/// Rust side of a %s: integers arrive as i32, records by pointer.\n"
                    "pub type %s = unsafe extern \"C\" fn(%s)%s;\n"
                    "/// Sets the Rust function behind %s and returns the routine to\n"
                    "/// give the Toolbox (cast it to the UPP type it wants). One at a time.\n"
                    "#[inline] pub unsafe fn %s_from(f: %s) -> %s { mrt::mrt_cbset_%s(f) as u32 as usize as %s }"
                    % (name, fn, ", ".join(rpar), rret, name, name, fn, name, name, name))
        ext.append("    pub fn mrt_cbset_%s(f: %s) -> i32;" % (name, fn))
    return rust, ext, glue


def main():
    args = sys.argv[1:]
    stubs = {"--carbon": [], "--ppc": []}
    while set(args) & set(stubs):
        i = next(i for i, a in enumerate(args) if a in stubs)
        stubs[args[i]].append(args[i + 1])
        del args[i:i + 2]
    mv, header, outdir = args[:3]
    lib = lib_routines(args[3:])
    carbon = cfm_routines(stubs["--carbon"]) if stubs["--carbon"] else set()
    ppc = cfm_routines(stubs["--ppc"]) if stubs["--ppc"] else set()
    d = Defs()
    d.load(mv)
    g = Gen(d)
    g.value_names = {n for n, v in d.enums} | {p[1] for p in header_protos(header, lib, carbon, ppc)}
    names, rfns, glue, skipped = calls(g, header, lib, carbon, ppc)
    cbr, cbe, cbg = callbacks(g, header)
    g.types()
    g.consts(names)
    g.lowmem(names)
    os.makedirs(os.path.join(outdir, "src"), exist_ok=True)
    os.makedirs(os.path.join(outdir, "glue"), exist_ok=True)
    with open(os.path.join(outdir, "src", "generated.rs"), "w") as f:
        f.write("// Generated by gen.py from Retro68's multiversal definitions. Do not edit.\n")
        f.write("#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]\n")
        f.write("#![allow(clippy::all)]\n")
        f.write("use core::ffi::c_void;\n\n")
        f.write("\n".join(g.out))
        f.write("\n// ---- calls ----\n\n")
        f.write("\n".join(x[0] for x in rfns))
        f.write("\n\n// ---- callbacks (Pascal routines the Toolbox calls) ----\n\n")
        f.write("\n".join(cbr))
        f.write("\n\nmod mrt {\n    use super::*;\n    extern \"C\" {\n")
        f.write("\n".join(x[1] for x in rfns + [(None, e) for e in cbe]))
        f.write("\n    }\n}\n")
    with open(os.path.join(outdir, "glue", "toolbox.c"), "w") as f:
        f.write("/* Generated by gen.py from Multiverse.h. Do not edit.\n"
                " * One C function per Toolbox call for the Rust bindings: the trap,\n"
                " * Pascal calling and register traps stay with the C header. */\n")
        f.write("#include \"Multiverse.h\"\n\n")
        f.write("\n".join(glue))
        f.write("\n/* ---- callbacks ---- */\n\n")
        f.write("\n".join(cbg))
    print("calls %d, skipped %d, callbacks %d" % (len(names), len(skipped), len(cbe)))
    if os.environ.get("GEN_VERBOSE"):
        print("skipped:", " ".join(skipped))


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""gen_apple.py -- macos-sys bindings for what only Apple's headers have.

    gen_apple.py MULTIVERSAL_DIR MULTIVERSE_H APPLE_CINCLUDES CC OUT_DIR

Run at build time, on a machine that has Apple's Universal Interfaces
(toolchain/universal/CIncludes). The output (apple.rs, apple_glue.c)
goes to OUT_DIR in the build tree and must never be committed or
shipped as source: it is derived from Apple's headers.

It preprocesses every header with CC, reads the trap calls, records,
typedefs, enums and Pascal callback types, and keeps what the free
bindings (gen.py) do not have. Record sizes come from CC (sizeof), so
each Rust record is checked against the C layout.
"""
import os
import re
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gen  # noqa: E402

SKIP_HEADERS = {
    # obsolete names that #error, kernel-only and C++ headers
    "Desk.h", "FragLoad.h", "GestaltEqu.h", "mistream.h", "OpenTptModule.h",
    "OpenTptPCISupport.h", "OpenTransportProtocol.h", "OpenTransportKernel.h",
}

TOKEN = re.compile(r"""
    (?P<ws>\s+)
  | (?P<id>[A-Za-z_]\w*)
  | (?P<num>0[xX][0-9a-fA-F]+[uUlL]*|\d+[uUlL]*)
  | (?P<chr>'(?:\\.|[^'\\])*')
  | (?P<str>"(?:\\.|[^"\\])*")
  | (?P<op>\.\.\.|<<|>>|->|&&|\|\||[-+*/%&|^~!<>=?:;,.(){}\[\]])
""", re.X)

KW = {"unsigned", "signed", "short", "long", "int", "char", "double", "float",
      "void", "_Bool"}
DROP = {"extern", "static", "inline", "__inline__", "__inline", "register",
        "volatile", "__extension__", "auto", "__restrict", "restrict"}


def tokens(text):
    out = []
    for m in TOKEN.finditer(text):
        k = m.lastgroup
        if k == "ws":
            continue
        out.append(m.group(k))
    return out


def strip_attrs(toks):
    """Removes __attribute__((...)); returns (tokens, pascal?)"""
    out, pascal, i = [], False, 0
    while i < len(toks):
        t = toks[i]
        if t in ("__attribute__", "__asm__", "asm", "__asm"):
            j, depth = i + 1, 0
            while j < len(toks):
                if toks[j] == "(":
                    depth += 1
                elif toks[j] == ")":
                    depth -= 1
                    if depth == 0:
                        break
                if toks[j] == "__pascal__":
                    pascal = True
                j += 1
            i = j + 1
            continue
        if t not in DROP:
            out.append(t)
        i += 1
    return out, pascal


def split_decls(toks):
    """Top-level declarations; function bodies are dropped."""
    decls, cur, depth, i = [], [], 0, 0
    while i < len(toks):
        t = toks[i]
        if t == "{" and depth == 0 and cur and cur[-1] == ")" and "=" not in cur:
            d = 1                                   # a function body
            i += 1
            while i < len(toks) and d:
                d += {"{": 1, "}": -1}.get(toks[i], 0)
                i += 1
            cur = []
            continue
        cur.append(t)
        if t in "{":
            depth += 1
        elif t == "}":
            depth -= 1
        elif t == ";" and depth == 0:
            decls.append(cur[:-1])
            cur = []
        i += 1
    return decls


class Parser:
    def __init__(self):
        self.typedefs = {}      # name -> type string
        self.records = {}       # name -> dict(kind, members, bitfield)
        self.tags = {}          # struct tag -> record name used
        self.funptrs = {}       # name -> (ret, argtext, pascal)
        self.enums = []         # (name, value)
        self.enum_vals = {}
        self.protos = []        # (ret, name, argtext)
        self.anon = 0

    # --- expressions --------------------------------------------------------
    def eval(self, toks):
        s = []
        for t in toks:
            if t.startswith("'"):
                b = t[1:-1].encode("latin-1").decode("unicode_escape").encode("latin-1")
                s.append(str(int.from_bytes(b, "big")))
            elif re.match(r"^(0[xX][0-9a-fA-F]+|\d+)[uUlL]*$", t):
                s.append(re.sub(r"[uUlL]+$", "", t))
            elif t in self.enum_vals:
                s.append(str(self.enum_vals[t]))
            elif t in ("+", "-", "*", "/", "%", "<<", ">>", "|", "&", "^", "~", "(", ")"):
                s.append("//" if t == "/" else t)
            elif re.match(r"^[A-Za-z_]\w*$", t):
                s.append("CAST")                    # a cast type: dropped below
            else:
                return None
        e = " ".join(s)
        e = re.sub(r"\(\s*(CAST\s*)+\*?\s*\)", " ", e)
        if "CAST" in e:
            return None
        try:
            return eval(e, {"__builtins__": {}}, {})
        except Exception:
            return None

    # --- declarations -------------------------------------------------------
    def specifier(self, toks, i):
        """-> (type string or record name, next index)"""
        words = []
        while i < len(toks):
            t = toks[i]
            if t in ("struct", "union"):
                kind = t
                i += 1
                tag = None
                if i < len(toks) and re.match(r"^\w+$", toks[i]):
                    tag = toks[i]
                    i += 1
                if i < len(toks) and toks[i] == "{":
                    j = self.match(toks, i)
                    members, bit = self.members(toks[i + 1:j])
                    name = tag or "anon%d" % self.anon
                    if not tag:
                        self.anon += 1
                    self.records[name] = dict(kind=kind, members=members, bitfield=bit,
                                              tag=tag)
                    i = j + 1
                    words.append(("rec", name))
                else:
                    words.append(("tag", tag))
                continue
            if t == "enum":
                i += 1
                if i < len(toks) and re.match(r"^\w+$", toks[i]):
                    i += 1
                if i < len(toks) and toks[i] == "{":
                    j = self.match(toks, i)
                    self.enum_body(toks[i + 1:j])
                    i = j + 1
                words.append(("enum", None))
                continue
            if t == "const":
                i += 1
                continue
            if t in KW:
                words.append(("kw", t))
                i += 1
                continue
            if re.match(r"^[A-Za-z_]\w*$", t) and not words:
                words.append(("name", t))           # a typedef name
                i += 1
                break
            break
        if not words:
            return None, i
        if words[0][0] == "rec":
            return words[0][1], i
        if words[0][0] == "tag":
            return words[0][1], i
        if words[0][0] == "enum":
            return "long", i
        if words[0][0] == "name":
            return words[0][1], i
        base = " ".join(w[1] for w in words if w[0] == "kw")
        base = re.sub(r"\bint\b", "", base).strip() if base not in ("int", "unsigned int") else base
        base = {"signed": "int", "signed char": "signed char", "long int": "long",
                "short int": "short", "unsigned long int": "unsigned long",
                "unsigned short int": "unsigned short", "": "int"}.get(base, base)
        return base, i

    def match(self, toks, i):
        open_, close = toks[i], {"{": "}", "(": ")", "[": "]"}[toks[i]]
        d = 0
        for j in range(i, len(toks)):
            if toks[j] == open_:
                d += 1
            elif toks[j] == close:
                d -= 1
                if d == 0:
                    return j
        return len(toks) - 1

    def declarator(self, toks, base, const):
        """-> (name, type string, kind) kind: var|func|funptr"""
        ptrs, i = 0, 0
        while i < len(toks) and toks[i] in ("*", "const"):
            if toks[i] == "*":
                ptrs += 1
            i += 1
        rest = toks[i:]
        if rest[:2] == ["(", "*"]:                  # (*name)(args)
            j = self.match(rest, 0)
            inner = [t for t in rest[2:j] if t != "const"]
            name = inner[0] if inner else None
            if j + 1 < len(rest) and rest[j + 1] == "(":
                k = self.match(rest, j + 1)
                return name, " ".join(rest[j + 2:k]), "funptr"
            return name, "ProcPtr", "var"
        if not rest:
            return None, self.typestr(base, const, ptrs, []), "var"
        name = rest[0] if re.match(r"^\w+$", rest[0]) else None
        j = 1 if name else 0
        if j < len(rest) and rest[j] == "(":
            k = self.match(rest, j)
            return name, " ".join(rest[j + 1:k]), "func"
        arrays = []
        while j < len(rest) and rest[j] == "[":
            k = self.match(rest, j)
            v = self.eval(rest[j + 1:k]) if k > j + 1 else 0
            arrays.append(v if isinstance(v, int) else None)
            j = k + 1
        if None in arrays:
            return name, None, "var"
        return name, self.typestr(base, const, ptrs, arrays), "var"

    def typestr(self, base, const, ptrs, arrays):
        if base is None:
            return None
        s = ("const " if const and ptrs else "") + base + "*" * ptrs
        return s + "".join("[%d]" % n for n in arrays)

    def split_commas(self, toks):
        parts, cur, d = [], [], 0
        for t in toks:
            if t in "([{":
                d += 1
            elif t in ")]}":
                d -= 1
            if t == "," and d == 0:
                parts.append(cur)
                cur = []
            else:
                cur.append(t)
        if cur:
            parts.append(cur)
        return parts

    def members(self, toks):
        out, bit = [], False
        for d in split_decls(toks + [";"]) if toks else []:
            d, _ = strip_attrs(d)
            if not d:
                continue
            const = d[0] == "const" or "const" in d[:3]
            base, i = self.specifier(d, 0)
            if base is None:
                return None, bit
            decls = self.split_commas(d[i:]) or [[]]
            for dd in decls:
                if ":" in dd:
                    bit = True
                    dd = dd[:dd.index(":")]
                name, t, kind = self.declarator(dd, base, const)
                if kind == "funptr":
                    t = "ProcPtr"
                if t is None:
                    return None, bit
                out.append({"name": name or "u%d" % len(out), "type": t})
        return out, bit

    def enum_body(self, toks):
        val = -1
        for part in self.split_commas(toks):
            if not part:
                continue
            name = part[0]
            if len(part) > 2 and part[1] == "=":
                v = self.eval(part[2:])
                if v is None:
                    val = None
                    continue
                val = v
            elif val is None:
                continue
            else:
                val += 1
            self.enum_vals[name] = val
            self.enums.append((name, val))

    def decl(self, toks):
        toks, pascal = strip_attrs(toks)
        if not toks:
            return
        typedef = toks[0] == "typedef"
        if typedef:
            toks = toks[1:]
        trap, depth = None, 0
        for k, t in enumerate(toks):           # an "=" outside braces: the trap words
            depth += {"{": 1, "}": -1, "(": 1, ")": -1}.get(t, 0)
            if t == "=" and depth == 0 and not typedef:
                trap, toks = toks[k + 1:], toks[:k]
                break
        const = "const" in toks[:2]
        base, i = self.specifier(toks, 0)
        if base is None:
            return
        for dd in self.split_commas(toks[i:]):
            name, t, kind = self.declarator(dd, base, const)
            if not name:
                continue
            if typedef:
                if kind == "funptr":
                    self.funptrs[name] = (self.typestr(base, const, 0, []), t, pascal)
                elif kind == "var" and t:
                    if t == name:
                        continue
                    if t in self.records and self.records[t]["tag"] is None:
                        self.records[name] = self.records.pop(t)   # typedef struct {...} Name
                    elif t != name:
                        self.typedefs[name] = t
            elif kind == "func" and trap and pascal:
                ptrs = dd[:dd.index(name)].count("*") if name in dd else 0
                self.protos.append((self.typestr(base, const, ptrs, []), name, t))


def preprocess(cc, inc, headers, mode="-E"):
    src = "".join("#include <%s>\n" % h for h in headers)
    with tempfile.NamedTemporaryFile("w", suffix=".c", delete=False) as f:
        f.write(src)
        name = f.name
    try:
        args = [cc, "-E", "-P"] if mode == "-E" else [cc, "-fsyntax-only", "-w"]
        r = subprocess.run(args + ["-I" + inc, name], capture_output=True)
        return r.returncode, r.stdout.decode("latin-1"), r.stderr.decode("latin-1")
    finally:
        os.unlink(name)


def usable_headers(cc, inc):
    hs = sorted(h for h in os.listdir(inc)
                if h.endswith(".h") and not h.endswith(".k.h") and h not in SKIP_HEADERS)
    for _ in range(80):
        rc, out, err = preprocess(cc, inc, hs, "-fsyntax-only")
        if rc == 0:
            rc, out, err = preprocess(cc, inc, hs)
            if rc == 0:
                return hs, out
        # drop the top-level header behind the first error (it and the
        # one it clashes with cannot both be used)
        first = err[:err.find("error")] if "error" in err else err
        top = re.findall(r"from \S+\.c:(\d+)", first)
        bad = set(re.findall(r"/(\w+\.h):\d+:\d+: (?:fatal )?error", err)[:1])
        if top:
            bad = {hs[int(top[-1]) - 1]}
        else:
            m = re.search(r"\.c:(\d+):\d+: (?:fatal )?error", err)
            if m:
                bad = {hs[int(m.group(1)) - 1]}
        if not bad & set(hs):
            sys.exit("gen_apple: cannot preprocess the headers:\n" + err[-2000:])
        hs = [h for h in hs if h not in bad]
    sys.exit("gen_apple: too many failing headers")


def c_sizes(cc, inc, headers, names):
    """sizeof for each type name, from the compiler; unknown ones left out."""
    names = list(names)
    for _ in range(60):
        lines = ["#include <%s>" % h for h in headers]
        first = len(lines) + 1
        lines += ["char mrt_sz_%d[sizeof(%s)];" % (k, n) for k, n in enumerate(names)]
        with tempfile.TemporaryDirectory() as d:
            c = os.path.join(d, "s.c")
            o = os.path.join(d, "s.o")
            open(c, "w").write("\n".join(lines) + "\n")
            r = subprocess.run([cc, "-c", "-fno-common", "-w", "-I" + inc, c, "-o", o],
                               capture_output=True)
            if r.returncode != 0:
                err = r.stderr.decode("latin-1")
                bad = {int(n) for n in re.findall(r"s\.c:(\d+):\d+: error", err)}
                bad = {n - first for n in bad if n >= first}
                if not bad:
                    sys.exit("gen_apple: size probe failed:\n" + err[-2000:])
                names = [n for k, n in enumerate(names) if k not in bad]
                continue
            nm = cc[:-3] + "nm" if cc.endswith("gcc") else "nm"
            out = subprocess.run([nm, "-S", o], capture_output=True).stdout.decode()
            sizes = {}
            for line in out.splitlines():
                p = line.split()
                if len(p) == 4 and p[3].startswith("mrt_sz_"):
                    sizes[names[int(p[3][7:])]] = int(p[1], 16)
            return sizes
    sys.exit("gen_apple: size probe did not settle")


class Layout:
    """Sizes as the Rust side lays records out: packed(2), like GCC's 68k
    layout. -> (size, align) or None when unknown."""
    SIZES = {"i8": 1, "u8": 1, "i16": 2, "u16": 2, "i32": 4, "u32": 4,
             "i64": 8, "u64": 8, "f32": 4, "f64": 8}

    def __init__(self, g):
        self.g, self.cache = g, {}

    def of(self, t, depth=0):
        if depth > 40:
            return None
        base, const, ptrs, arrays = gen.parse_type(t)
        if ptrs:
            r = (4, 2)
        else:
            r = self.base(base, depth)
        if r is None:
            return None
        size, al = r
        for n in arrays:
            size *= n
        return size, al

    def base(self, base, depth):
        rt = self.g.rust_type(base)
        if rt in self.SIZES:
            n = self.SIZES[rt]
            return n, 1 if n == 1 else 2
        d = self.g.d
        if base in d.funptrs or base in ("ProcPtr",):
            return 4, 2
        if base in d.records:
            return self.record(base, depth)
        if base in d.typedefs:
            return self.of(d.typedefs[base], depth + 1)
        return None

    def record(self, name, depth):
        if name in self.cache:
            return self.cache[name]
        self.cache[name] = None                     # recursion guard
        r = self.g.d.records[name]
        if not r.get("members"):
            res = (r["size"], 2) if r.get("size") else None
        else:
            size, al = 0, 1
            for m in r["members"]:
                if "type" not in m:
                    res = None
                    break
                x = self.of(m["type"], depth + 1)
                if x is None:
                    self.cache[name] = None
                    return None
                ms, ma = x
                al = max(al, ma)
                if r["kind"] == "union":
                    size = max(size, ms)
                else:
                    size += (-size) % ma
                    size += ms
            size += (-size) % al
            res = (size, al)
        self.cache[name] = res
        return res


def free_names(generated_rs):
    types, values = set(), set()
    for m in re.finditer(r"^(?:#\[cfg\(.*?\)\] )?(?:#\[inline\] )?pub (?:unsafe )?(type|struct|union|const|fn) (\w+)",
                         open(generated_rs).read(), re.M):
        (types if m.group(1) in ("type", "struct", "union") else values).add(m.group(2))
    return types, values


def main():
    mv, header, inc, cc, outdir = sys.argv[1:6]
    here = os.path.dirname(os.path.abspath(__file__))
    ftypes, fvalues = free_names(os.path.join(here, "src", "generated.rs"))

    headers, text = usable_headers(cc, inc)
    text = re.sub(r"^\s*#pragma[^\n]*$", "", text, flags=re.M)
    p = Parser()
    for d in split_decls(tokens(text)):
        try:
            p.decl(d)
        except (IndexError, ValueError):
            pass

    # The free definitions first; Apple's fill in the rest.
    d = gen.Defs()
    d.load(mv)
    new_records = {n for n in p.records if n not in d.records and n not in ftypes
                   and not n.startswith("anon")}
    new_typedefs = {n for n in p.typedefs if n not in d.typedefs and n not in ftypes
                    and n not in d.records}
    new_funptrs = {n for n in p.funptrs if n not in d.funptrs and n not in ftypes}
    sizes = c_sizes(cc, inc, headers, sorted(new_records | new_typedefs))

    for n in new_records:
        r = p.records[n]
        d.records[n] = dict(kind=r["kind"], members=None if r["bitfield"] else r["members"],
                            size=sizes.get(n), align=None)
    for n in new_typedefs:
        d.typedefs[n] = p.typedefs[n]
    d.funptrs |= new_funptrs
    # anonymous records used by typedefs/members stay reachable under their names
    for n, r in p.records.items():
        if n.startswith("anon") and n not in d.records:
            d.records[n] = dict(kind=r["kind"], members=None if r["bitfield"] else r["members"],
                                size=None, align=None)

    g = gen.Gen(d)
    # A record whose Rust layout would not match the compiler's sizeof
    # (it uses a type the two header sets define differently) becomes
    # opaque bytes of the right size.
    lay = Layout(g)
    for n in sorted(new_records):
        r = d.records[n]
        if r["members"] is None or r["size"] is None:
            continue
        x = lay.record(n, 0)
        if x is None or x[0] != r["size"]:
            r["members"] = None
            lay.cache.clear()
    g.value_names = fvalues | {n for n, v in p.enums} | {x[1] for x in p.protos}
    # Types both sets name but define as different kinds (a record in
    # one, an integer in the other): calls passing them by value would
    # be built wrongly, so they are left out.
    def apple_kind(n, seen=()):
        if n in p.funptrs:
            return "ptr"
        if n in p.records:
            return "rec"
        if n in p.typedefs and n not in seen:
            b, c, ptrs, arr = gen.parse_type(p.typedefs[n])
            return "ptr" if ptrs or arr else apple_kind(b, seen + (n,))
        return "scalar"

    def free_kind(n):
        r = g.resolve(n)
        return None if r is None else {"rec": "rec", "ptr": "ptr", "array": "ptr"}.get(r[0], "scalar")

    clash = {n for n in set(p.records) | set(p.typedefs)
             if n in ftypes and free_kind(n) and free_kind(n) != apple_kind(n)}

    def clean(r, argtext):
        names = [gen.parse_type(r)] + [gen.parse_type(t) for t, _ in (gen.parse_args(argtext) or [])]
        return not any(b in clash and not ptrs and not arr for b, c, ptrs, arr in names)

    protos = [(r, n, a) for r, n, a in p.protos if n not in fvalues and clean(r, a)]
    names, rfns, glue, skipped = gen.calls_from(g, protos)
    cbs = [(r, n, a) for n, (r, a, pas) in p.funptrs.items() if pas and n in new_funptrs]
    cbr, cbe, cbg = gen.callbacks_from(g, cbs)

    out = g.out
    out.append("// ---- types (Apple's headers) ----\n")
    for n in sorted(new_typedefs):
        t = d.typedefs[n]
        rt = g.rust_type(t)
        b, c, ptrs, arr = gen.parse_type(t)
        if rt is None and ptrs and not arr:
            rt = "*mut " * (ptrs - 1) + "*mut c_void"   # an opaque handle
        if rt is None:
            continue
        out.append("pub type %s = %s;" % (n, rt))
    for n in sorted(new_funptrs):
        out.append("pub type %s = *const c_void;  // a Pascal routine" % n)
    for n in sorted(new_records | {k for k in d.records if k.startswith("anon")}):
        r = d.records[n]
        g.record(n, r["kind"], r["members"], r["size"], r["align"])
    while g.nested:
        n, kind, ms = g.nested.pop(0)
        g.record(n, kind, ms, None, None)
    out.append("\n// ---- constants (Apple's headers) ----\n")
    for n, v in p.enums:
        if n in fvalues or n in names:
            continue
        fvalues.add(n)
        if not -2**31 <= v < 2**32:
            continue
        out.append("pub const %s: i32 = %d;" % (n, v - 2**32 if v >= 2**31 else v))

    os.makedirs(outdir, exist_ok=True)
    with open(os.path.join(outdir, "apple.rs"), "w") as f:
        f.write("// Generated by gen_apple.py from Apple's Universal Interfaces at\n"
                "// build time. Do not commit or ship this file.\n")
        f.write("\n".join(out))
        f.write("\n\n// ---- calls (Apple's headers) ----\n\n")
        f.write("\n".join(x[0] for x in rfns))
        f.write("\n\n// ---- callbacks (Apple's headers) ----\n\n")
        f.write("\n".join(cbr))
        f.write("\n\nmod mrt {\n    use super::*;\n    extern \"C\" {\n")
        f.write("\n".join([x[1] for x in rfns] + cbe))
        f.write("\n    }\n}\n")
    with open(os.path.join(outdir, "apple_glue.c"), "w") as f:
        f.write("/* Generated by gen_apple.py from Apple's Universal Interfaces at build\n"
                " * time. Do not commit or ship this file. */\n")
        f.write("".join("#include <%s>\n" % h for h in headers) + "\n")
        f.write("\n".join(glue))
        f.write("\n".join(cbg))
    print("gen_apple: %d headers, calls %d (skipped %d), callbacks %d, records %d, sizes %d,"
          " clashing types %d" % (len(headers), len(names), len(skipped), len(cbe),
                                  len(new_records), len(sizes), len(clash)))
    if os.environ.get("GEN_VERBOSE"):
        print("clash:", " ".join(sorted(clash)))


if __name__ == "__main__":
    main()

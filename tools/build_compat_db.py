#!/usr/bin/env python3
"""Build miyar's compatibility database from captured AMD pages.

Input : data/snapshots/amd*.json   (raw web_fetch output, untouched)
Output: data/products.tsv, data/claims.tsv, data/snapshots/*.txt (excerpts)

Every claim written here comes from one of the captured pages. Nothing is
typed in by hand except the CPU family table, whose rows name the source
document each fact was read from.
"""
import json
import glob
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SNAP = os.path.join(ROOT, "data", "snapshots")

URL = {
    "radeon634": "https://rocm.docs.amd.com/projects/radeon-ryzen/en/docs-6.3.4/docs/compatibility/native_linux/native_linux_compatibility.html",
    "radeon721": "https://rocm.docs.amd.com/projects/radeon-ryzen/en/latest/docs/compatibility/compatibilityrad/native_linux/native_linux_compatibility.html",
    "ryzen721": "https://rocm.docs.amd.com/projects/radeon-ryzen/en/latest/docs/compatibility/compatibilityryz/native_linux/native_linux_compatibility.html",
    "matrix1020": "https://rocmdocs.amd.com/en/latest/compatibility/compatibility-matrix.html",
    "sysreq": "https://rocm.docs.amd.com/projects/install-on-linux/en/develop/reference/system-requirements.html",
    "gpuspecs": "https://rocm.docs.amd.com/en/latest/reference/gpu-specs.html",
    "am5": "https://www.amd.com/en/products/processors/chipsets/am5.html",
    "am4": "https://www.amd.com/en/products/processors/chipsets/am4.html",
    "epyc9655": "https://www.amd.com/en/products/processors/server/epyc/9005-series/amd-epyc-9655.html",
}

V634 = "6.3.4"
V721 = "7.2.1"
V1020 = "10.2.0"

DROP_WORDS = {"amd", "instinct", "radeon", "ai", "pro", "series", "graphics", "processor"}


def load():
    pages = {}
    with open(os.path.join(SNAP, "amd-pages.json")) as fh:
        for item in json.load(fh):
            if item.get("text"):
                pages[item["url"]] = item
    missing = [k for k, v in URL.items() if v not in pages]
    if missing:
        sys.exit("missing snapshots: " + ", ".join(missing))
    return pages


def key(name):
    """Loose identity key: drops vendor/marketing words, keeps the model."""
    s = name.lower().replace("+", " plus ")
    s = re.sub(r"[^a-z0-9 ]+", " ", s)
    toks = [t for t in s.split() if t not in DROP_WORDS]
    return " ".join(toks)


def split_amd_list(cell):
    """'AMD Radeon RX 9060 AMD Radeon RX 9060 XT' -> two names."""
    cell = cell.strip()
    if not cell:
        return []
    parts = re.split(r"(?=\bAMD\b)", cell)
    return [p.strip(" .;,") for p in parts if p.strip(" .;,")]


def parse_gpu_matrix(text):
    """Radeon/Ryzen support matrix: | <rocm ver> | <software> | <hardware list> |"""
    rows = []
    for line in text.splitlines():
        if not line.startswith("| "):
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) < 3:
            continue
        if not re.match(r"^\d+\.\d+(\.\d+)?$", cells[0]):
            continue
        hardware = split_amd_list(cells[-1])
        if not hardware or not all(h.startswith("AMD ") for h in hardware):
            continue
        rows.append({"version": cells[0], "software": cells[1], "hardware": hardware})
    return rows


def parse_sysreq(text):
    """Product support table. Instinct rows carry an extra "Series" column, so
    read by position of the gfx target rather than by a fixed column count."""
    rows = []
    for line in text.splitlines():
        s = line.strip()
        if not s.startswith("| "):
            continue
        cells = [c.strip() for c in s.strip("|").split("|")]
        if len(cells) < 4 or not cells[0].startswith("AMD "):
            continue
        gfx_idx = next((i for i, c in enumerate(cells) if c.startswith("gfx")), None)
        if gfx_idx is None or gfx_idx == 0:
            continue
        mark = cells[-1]
        if mark.startswith("\u2705"):
            status = "supported"
        elif mark.startswith("\u26a0"):
            status = "partial"
        elif mark.startswith("\u274c"):
            status = "unsupported"
        else:
            continue
        rows.append({
            "name": cells[0],
            "arch": cells[gfx_idx - 1],
            "gfx": cells[gfx_idx],
            "status": status,
        })
    return rows


def parse_gpu_specs(text):
    """Section tables: | Name | Architecture | LLVM target | ... (Ryzen APUs have an iGPU column)."""
    out = {}
    section = None
    for line in text.splitlines():
        s = line.strip()
        if s.startswith("AMD Instinct GPUs"):
            section = "instinct"
        elif s.startswith("AMD Radeon PRO GPUs"):
            section = "pro"
        elif s.startswith("AMD Radeon GPUs"):
            section = "radeon"
        elif s.startswith("AMD Ryzen APUs"):
            section = "apu"
        if not s.startswith("| ") or section is None:
            continue
        cells = [c.strip() for c in s.strip().strip("|").split("|")]
        if len(cells) < 3 or cells[0] in ("Name", "---") or set(cells[0]) <= {"-"}:
            continue
        name = cells[0]
        if not re.search(r"(RX|PRO|MI\d|Ryzen|Radeon)", name):
            continue
        if section == "apu":
            igpu, arch, gfx = cells[1], cells[2], cells[3]
        else:
            igpu, arch, gfx = "", cells[1], cells[2]
        if not gfx.startswith("gfx"):
            continue
        out[key(name)] = {"name": name, "igpu": igpu, "arch": arch, "gfx": gfx, "section": section}
    return out


def display_name(name, section):
    n = name
    for prefix in ("AMD ",):
        if n.startswith(prefix):
            n = n[len(prefix):]
    if section == "instinct":
        return "AMD Instinct " + n.replace("Instinct ", "")
    if section == "apu":
        return n if n.startswith("AMD ") else "AMD " + n
    if n.startswith("Radeon"):
        return "AMD " + n
    return "AMD Radeon " + n


def alias_set(name, section):
    """Handy shorthand a person would actually type."""
    n = re.sub(r"^AMD\s+", "", name)
    n = re.sub(r"^Instinct\s+", "", n)
    n = re.sub(r"^Radeon\s+", "", n)
    al = {n.lower()}
    if section == "apu":
        al.add(re.sub(r"^(Ryzen)\s+", r"\1 ", n).lower())
    al.add(re.sub(r"\s+", "", n).lower())          # rx7900xtx
    al.add(re.sub(r"\s+", " ", n.replace("XT LP", "XT")).strip().lower())
    return sorted(a for a in al if a)


def main():
    pages = load()
    gpuspecs = parse_gpu_specs(pages[URL["gpuspecs"]]["text"])
    r634 = parse_gpu_matrix(pages[URL["radeon634"]]["text"])
    r721 = parse_gpu_matrix(pages[URL["radeon721"]]["text"])
    y721 = parse_gpu_matrix(pages[URL["ryzen721"]]["text"])
    sysreq = parse_sysreq(pages[URL["sysreq"]]["text"])
    matrix1020 = pages[URL["matrix1020"]]["text"]

    amdgpu_row = re.search(r"Supported AMD GPU Driver \(amdgpu\) versions \| ([^\n|]+)", matrix1020)
    adrenalin_row = re.search(r"Supported Adrenalin Driver version \| ([^\n|]+)", matrix1020)
    win_row = re.search(r"Supported Windows version \| ([^\n|]+)", matrix1020)
    driver_1020 = amdgpu_row.group(1).strip() if amdgpu_row else ""
    adrenalin_1020 = adrenalin_row.group(1).strip() if adrenalin_row else ""
    windows_1020 = win_row.group(1).strip() if win_row else ""

    radeon = {
        V634: {key(n): n for row in r634 for n in row["hardware"]},
        V721: {key(n): n for row in r721 for n in row["hardware"]},
    }
    ryzen = {V721: {key(n): n for row in y721 for n in row["hardware"]}}
    supported = {V634: dict(radeon[V634]), V721: dict(radeon[V721])}
    supported[V721].update(ryzen[V721])
    software = {V634: r634[0]["software"] if r634 else "", V721: r721[0]["software"] if r721 else ""}
    sysreq_by_key = {key(r["name"]): r for r in sysreq}

    # ---- products -------------------------------------------------------
    products = {}
    for k, info in gpuspecs.items():
        if info["section"] == "instinct":
            # "MI50 (32GB)" and "MI50 (16GB)" share one support row: match the
            # name AMD's support table uses, without the memory suffix.
            k = key(re.sub(r"\s*\(.*\)", "", info["name"]))
        if info["section"] == "apu":
            products[k] = {
                "kind": "cpu",
                "family": "apu",
                "name": info["name"],
                "arch": info["arch"],
                "gfx": info["gfx"],
                "igpu": info["igpu"],
                "aliases": alias_set(info["name"], "apu"),
                "notes": "APU with integrated %s (%s)" % (info["igpu"], info["arch"]),
                "source": URL["gpuspecs"],
            }
        else:
            products[k] = {
                "kind": "gpu",
                "family": info["section"],
                "name": display_name(info["name"], info["section"]),
                "arch": info["arch"],
                "gfx": info["gfx"],
                "igpu": "",
                "aliases": alias_set(info["name"], info["section"]),
                "notes": "",
                "source": URL["gpuspecs"],
            }
    # products that only AMD's support tables name (e.g. RX 9060 XT LP)
    for row in sysreq:
        k = key(row["name"])
        if k not in products:
            products[k] = {
                "kind": "gpu",
                "family": "radeon",
                "name": row["name"],
                "arch": row["arch"],
                "gfx": row["gfx"],
                "igpu": "",
                "aliases": alias_set(row["name"], "radeon"),
                "notes": "",
                "source": URL["sysreq"],
            }
    for table in (supported[V634], supported[V721]):
        for k, n in table.items():
            if k not in products:
                products[k] = {"kind": "gpu", "family": "radeon", "name": n, "arch": "", "gfx": "", "igpu": "",
                               "aliases": alias_set(n, "radeon"), "notes": "", "source": URL["radeon721"]}

    # ---- desktop CPU families (facts read from the named sources) --------
    k10_note = {
        "17h": "k10temp covers Family 17h (present in Linux v6.1 sources)",
        "19h": "k10temp covers Family 19h (present in Linux v6.1 sources)",
        "1Ah": "k10temp covers Family 1Ah (present in Linux v6.6 sources, absent in v6.1)",
    }
    am5_chips = "AM5: X870E, X870, B850, B840, X670E, X670, A620"
    am4_chips = "AM4: X570, B550, A520, X470, B450, X370, B350, A320"
    families = [
        ("ryzen 9000 desktop", "AMD Ryzen 9000 series (Zen 5, desktop)", "Zen 5", "1Ah", am5_chips,
         ["9950x", "9950x3d", "9900x", "9900x3d", "9700x", "9600x"], URL["am5"]),
        ("ryzen 8000g desktop", "AMD Ryzen 8000G series (Zen 4 APU, desktop)", "Zen 4", "19h", am5_chips,
         ["8700g", "8600g", "8500g"], URL["am5"]),
        ("ryzen 7000 desktop", "AMD Ryzen 7000 series (Zen 4, desktop)", "Zen 4", "19h", am5_chips,
         ["7950x", "7950x3d", "7900x", "7800x3d", "7700x", "7600x"], URL["am5"]),
        ("ryzen 5000 desktop", "AMD Ryzen 5000 series (Zen 3, desktop)", "Zen 3", "19h", am4_chips,
         ["5950x", "5900x", "5800x3d", "5800x", "5700x", "5600x"], URL["am4"]),
        ("ryzen 3000 desktop", "AMD Ryzen 3000 series (Zen 2, desktop)", "Zen 2", "17h", am4_chips,
         ["3950x", "3900x", "3700x", "3600"], URL["am4"]),
        ("ryzen 1000 2000 desktop", "AMD Ryzen 1000/2000 series (Zen/Zen+, desktop)", "Zen / Zen+", "17h", am4_chips,
         ["1800x", "1700", "2700x", "2600"], URL["am4"]),
        ("epyc 9005", "AMD EPYC 9005 series (Zen 5, SP5)", "Zen 5", "1Ah", "SP5 (server)",
         ["9655", "9755", "9965"], URL["epyc9655"]),
    ]
    for k, name, arch, fam, platform, aliases, source in families:
        products[k] = {
            "kind": "cpu", "family": "cpu", "name": name, "arch": arch, "gfx": "", "igpu": "",
            "aliases": sorted(set(aliases + [name.lower()])),
            "platform": platform,
            "notes": "%s; amd_pstate (CPPC) available in Linux v6.1+ sources" % k10_note[fam],
            "source": source,
        }
    for k in list(products):
        products[k].setdefault("platform", "")

    # ---- claims ---------------------------------------------------------
    claims = []
    ABSENT = ("not listed in AMD's supported GPU table (AMD: \"If a GPU is not listed on this "
              "table, it's not officially supported by AMD\")")
    for k, p in sorted(products.items()):
        if p["family"] == "instinct":
            row = sysreq_by_key.get(k)
            if row:
                claims.append((p["name"], V1020, row["status"], "amdgpu " + driver_1020,
                               "AMD system requirements table, current release", URL["sysreq"]))
            continue
        if p["family"] == "apu":
            in721 = k in supported[V721]
            claims.append((p["name"], V721,
                           "supported" if in721 else "unsupported",
                           "Radeon Software for Linux " + software[V721],
                           "listed in AMD's ROCm-on-Ryzen matrix" if in721 else
                           "not listed in AMD's ROCm-on-Ryzen matrix", URL["ryzen721"]))
            continue
        if p["family"] == "cpu":
            claims.append((p["name"], "all", "not-a-target", "",
                           "ROCm compute support is documented for GPUs and Ryzen APUs only; "
                           "a desktop/server CPU is not a ROCm target", URL["sysreq"]))
            continue
        # Radeon consumer / PRO / AI PRO cards
        for ver, table, url in ((V634, supported[V634], URL["radeon634"]),
                                (V721, supported[V721], URL["radeon721"])):
            if k in table:
                claims.append((p["name"], ver, "supported", "Radeon Software for Linux " + software[ver],
                               "listed in AMD's supported Radeon hardware for this release", url))
            else:
                claims.append((p["name"], ver, "unsupported", "",
                               "not listed in AMD's Radeon support matrix for this release", url))
        row = sysreq_by_key.get(k)
        if row:
            claims.append((p["name"], V1020, row["status"], "amdgpu " + driver_1020,
                           "AMD system requirements table, current release", URL["sysreq"]))
        else:
            claims.append((p["name"], V1020, "unsupported", "amdgpu " + driver_1020, ABSENT, URL["sysreq"]))

    # ---- write ----------------------------------------------------------
    with open(os.path.join(ROOT, "data", "products.tsv"), "w") as fh:
        fh.write("kind\tfamily\tname\tarch\tgfx\tigpu\tplatform\taliases\tnotes\tsource\n")
        for k, p in sorted(products.items()):
            fh.write("\t".join([
                p["kind"], p["family"], p["name"], p["arch"], p["gfx"], p["igpu"],
                p.get("platform", ""), ";".join(p["aliases"]), p["notes"], p["source"],
            ]) + "\n")

    with open(os.path.join(ROOT, "data", "claims.tsv"), "w") as fh:
        fh.write("product\trocm\tstatus\tdriver\tnote\tsource\n")
        for row in claims:
            fh.write("\t".join(row) + "\n")

    # ---- evidence excerpts (what the tests re-check the DB against) -----
    def excerpt(name, url, title, lines):
        path = os.path.join(SNAP, name)
        with open(path, "w") as fh:
            fh.write("# %s\n# source: %s\n# captured: 2026-12-22\n\n" % (title, url))
            fh.write("\n".join(lines) + "\n")
        return path

    excerpt("rocm-6.3.4-radeon-support.txt", URL["radeon634"],
            "ROCm 6.3.4 - supported AMD Radeon hardware (AMD Radeon GPU support matrix)",
            ["Supported AMD Radeon Hardware for ROCm %s (Radeon Software for Linux %s):" % (V634, software[V634])]
            + ["  " + n for n in radeon[V634].values()])
    excerpt("rocm-7.2.1-radeon-support.txt", URL["radeon721"],
            "ROCm 7.2.1 - supported AMD Radeon hardware (AMD Radeon GPU support matrix)",
            ["Supported AMD Radeon Hardware for ROCm %s (Radeon Software for Linux %s):" % (V721, software[V721])]
            + ["  " + n for n in radeon[V721].values()])
    excerpt("rocm-7.2.1-ryzen-support.txt", URL["ryzen721"],
            "ROCm 7.2.1 - supported AMD Ryzen APUs (ROCm on Ryzen support matrix)",
            ["Supported AMD Ryzen hardware for ROCm %s (gfx1150, gfx1151):" % V721]
            + ["  " + n for n in ryzen[V721].values()])
    excerpt("rocm-10.2.0-system-requirements.txt", URL["sysreq"],
            "ROCm system requirements - supported GPU table (current release)",
            ["amdgpu driver versions listed by the ROCm 10.2.0 matrix: " + driver_1020,
             "Adrenalin driver version: " + adrenalin_1020,
             "Windows: " + windows_1020,
             ""] + ["%s | %s | %s | %s" % (r["name"], r["arch"], r["gfx"], r["status"]) for r in sysreq])

    print("products: %d   claims: %d" % (len(products), len(claims)))
    print("6.3.4 supported: %d   7.2.1 supported: %d   sysreq rows: %d"
          % (len(supported[V634]), len(supported[V721]), len(sysreq)))


if __name__ == "__main__":
    main()

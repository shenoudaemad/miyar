#!/usr/bin/env python3
"""Draw the ROCm compatibility matrix that ships in the README.

Everything plotted comes from data/products.tsv and data/claims.tsv, the same
files the binary embeds, so the picture cannot drift from what `miyar compat`
answers.
"""
import os
from collections import OrderedDict

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Rectangle

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GREEN = "#2f9e5f"
RED = "#c94b4b"
GREY = "#c9ced6"
INK = "#1d2126"


def load():
    products = OrderedDict()
    with open(os.path.join(ROOT, "data", "products.tsv")) as fh:
        next(fh)
        for line in fh:
            f = line.rstrip("\n").split("\t")
            if len(f) < 10:
                continue
            products[f[2]] = {"kind": f[0], "family": f[1], "arch": f[3], "gfx": f[4]}
    claims = {}
    versions = set()
    with open(os.path.join(ROOT, "data", "claims.tsv")) as fh:
        next(fh)
        for line in fh:
            f = line.rstrip("\n").split("\t")
            if len(f) < 6:
                continue
            if f[1] != "all":
                versions.add(f[1])
            claims[(f[0], f[1])] = f[2]
    return products, claims, sorted(versions, key=lambda v: tuple(int(x) for x in v.split(".")))


def pick(products, claims, versions):
    """Every product AMD supported in the oldest release, plus the interesting
    'no' cases, so the chart shows both sides of the answer."""
    rows = []
    for name, p in products.items():
        if p["kind"] != "gpu":
            continue
        marks = [claims.get((name, v), "unlisted") for v in versions]
        if "supported" in marks:
            rows.append((name, p, marks))
    # a few products AMD never supported, to show the red column exists
    for name, p in products.items():
        if p["kind"] != "gpu" or not p["arch"]:
            continue
        marks = [claims.get((name, v), "unlisted") for v in versions]
        if name in ("AMD Radeon PRO VII", "AMD Radeon RX 9050"):
            rows.append((name, p, marks))
    # consumer RX first, then PRO, then the rest; newest architecture on top
    def order(row):
        name, p, _ = row
        group = 0 if name.startswith("AMD Radeon RX") else (1 if "PRO" in name else 2)
        arch = {"RDNA4": 0, "RDNA3": 1, "RDNA2": 2, "RDNA": 3, "GCN5.1": 4}.get(p["arch"], 5)
        return (group, arch, name)
    rows.sort(key=order)
    return rows


def main():
    products, claims, versions = load()
    rows = pick(products, claims, versions)

    fig = plt.figure(figsize=(13.5, 8.6), dpi=170)
    fig.patch.set_facecolor("white")
    gs = fig.add_gridspec(1, 2, width_ratios=[3.1, 1.0], wspace=0.05,
                          left=0.235, right=0.965, top=0.855, bottom=0.115)

    ax = fig.add_subplot(gs[0, 0])
    ax.set_facecolor("white")
    cell_h = 1.0
    for i, (name, p, marks) in enumerate(rows):
        y = len(rows) - i - 1
        for j, mark in enumerate(marks):
            colour = {"supported": GREEN, "unsupported": RED}.get(mark, GREY)
            ax.add_patch(Rectangle((j + 0.06, y + 0.12), 0.88, 0.76,
                                   facecolor=colour, edgecolor="none"))
            ax.text(j + 0.5, y + 0.5, {"supported": "+", "unsupported": "–"}.get(mark, "·"),
                    ha="center", va="center", color="white", fontsize=13, weight="bold")
        ax.text(-0.25, y + 0.5, name.replace("AMD ", ""), ha="right", va="center",
                fontsize=9.2, color=INK)
        ax.text(0.25 + len(versions), y + 0.5, p["gfx"], ha="left", va="center",
                fontsize=8.2, color="#6b7280")
    for j, v in enumerate(versions):
        ax.text(j + 0.5, len(rows) + 0.15, "ROCm " + v, ha="center", va="bottom",
                fontsize=10.5, color=INK, weight="bold")
    ax.text(0.25 + len(versions), len(rows) + 0.15, "LLVM target", ha="left", va="bottom",
            fontsize=8.6, color="#6b7280")
    ax.set_xlim(-0.02, len(versions) + 0.62)
    ax.set_ylim(-0.2, len(rows) + 0.8)
    ax.axis("off")

    # right: how many of the products in this picture AMD supports per release
    counts = []
    for v in versions:
        counts.append(sum(1 for _, _, marks in rows if marks[versions.index(v)] == "supported"))
    ax2 = fig.add_subplot(gs[0, 1])
    bars = ax2.bar([v for v in versions], counts, color=GREEN, width=0.55)
    for bar, n in zip(bars, counts):
        ax2.text(bar.get_x() + bar.get_width() / 2, n + 0.4, str(n), ha="center",
                 fontsize=11, color=INK, weight="bold")
    ax2.set_title("supported, of the %d products\nshown on the left" % len(rows), fontsize=9.5,
                  color="#4b5563", pad=12)
    ax2.set_ylim(0, max(counts) + 4)
    ax2.tick_params(axis="x", labelsize=9.5, colors=INK)
    ax2.tick_params(axis="y", labelsize=8, colors="#6b7280")
    for side in ("top", "right"):
        ax2.spines[side].set_visible(False)
    ax2.spines["left"].set_color("#d1d5db")
    ax2.spines["bottom"].set_color("#d1d5db")

    fig.text(0.02, 0.955, "miyar · ROCm support matrix, built from AMD's own pages",
             fontsize=17, color=INK, weight="bold")
    fig.text(0.02, 0.912,
             "Every cell is a product listed (or not listed) in AMD's published support tables for that release. "
             "Database: %d products, %d claims." % (len(products), len(claims)),
             fontsize=9.5, color="#4b5563")
    fig.text(0.02, 0.045,
             "+ supported    – not listed / not supported    · not in that release's table\n"
             "Sources: AMD ROCm 6.3.4 Radeon matrix · ROCm 7.2.1 Radeon matrix · ROCm system requirements "
             "(captured 2026-12-22, URLs in data/snapshots/)",
             fontsize=8.2, color="#6b7280")

    out = os.path.join(ROOT, "docs", "images", "compat-matrix.png")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    fig.savefig(out, facecolor="white")
    print("wrote", out, "rows:", len(rows))


if __name__ == "__main__":
    main()

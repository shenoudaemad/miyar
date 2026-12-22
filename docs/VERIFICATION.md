# Verification record

What was compared, against which AMD page, and what the result was. Captures
are in `data/snapshots/`; the tests that enforce this are in
`tests/compat_cases.rs` and run with `cargo test`.

Captured: 2026-12-22. Toolchain: `cargo 1.100.1`.

## 1. Radeon RX 7900 XTX — supported in every release checked

| | |
| --- | --- |
| miyar says | `supported` at ROCm 6.3.4, 7.2.1 and 10.2.0 |
| AMD 6.3.4 page | lists `AMD Radeon RX 7900 XTX` under "Supported AMD Radeon Hardware" |
| AMD 7.2.1 page | lists `AMD Radeon RX 7900 XTX` |
| AMD system requirements | `AMD Radeon RX 7900 XTX \| RDNA3 \| gfx1100 \| ✅` |
| Result | **match** |

```
$ miyar compat "rx 7900 xtx"
  ROCm 10.2.0: SUPPORTED
  driver: amdgpu 31.70.1 31.70.0 …
```

## 2. Radeon RX 7800 XT — support arrived after 6.3.4

| | |
| --- | --- |
| miyar says | `unsupported` at 6.3.4, `supported` at 7.2.1 and 10.2.0 |
| AMD 6.3.4 page | does **not** list it (that release lists only the 7900 XTX / XT / GRE and the W7900 / W7800 cards) |
| AMD 7.2.1 page | lists `AMD Radeon RX 7800 XT` |
| Result | **match** — this is the case that makes the per-release database worth having |

```
$ miyar compat "rx 7800 xt"
    6.3.4   unsupported
    7.2.1   supported    Radeon Software 22.04 24.04 25.10
    10.2.0  supported    amdgpu 31.70.1 31.70.0 …
```

## 3. Radeon PRO VII — explicitly unsupported

| | |
| --- | --- |
| miyar says | `unsupported` |
| AMD system requirements | `AMD Radeon PRO VII \| GCN5.1 \| gfx906 \| ❌` |
| Result | **match** (and the row carries `gfx906`, the same value AMD prints) |

## 4. Radeon RX 9050 — documented hardware, not a supported part

| | |
| --- | --- |
| miyar says | `unsupported` at 10.2.0 |
| AMD GPU specifications | lists `Radeon RX 9050`, `gfx1200` |
| AMD system requirements | no row for it |
| AMD's own rule | "If a GPU is not listed on this table, it's not officially supported by AMD." |
| Result | **match** — the database records the absence, and the note quotes AMD's rule |

## 5. Ryzen AI Max+ 395 — a supported ROCm target

| | |
| --- | --- |
| miyar says | `supported` at 7.2.1, `gfx1151`, iGPU `Radeon 8060S` |
| AMD ROCm-on-Ryzen matrix | lists `AMD Ryzen AI Max+ 395` with architectures `gfx1150 gfx1151` |
| AMD GPU specifications | `AMD Ryzen AI Max+ 395 \| Radeon 8060S \| RDNA3.5 \| gfx1151` |
| Result | **match** |

## 6. Ryzen 9 9950X — not a ROCm compute target

| | |
| --- | --- |
| miyar says | `not-a-target`; platform `AM5: X870E, X870, B850, B840, X670E, X670, A620`; `k10temp` Family 1Ah; `amd_pstate` |
| AMD ROCm-on-Ryzen matrix | covers APUs only (no desktop SKUs) |
| AMD Socket AM5 page | "all AMD Socket AM5 motherboards are compatible with all AMD Socket AM5 processors … a BIOS update may be required for Ryzen 8000 and 9000 series processors on 600 series boards" |
| kernel `drivers/hwmon/k10temp.c` | comment "Common for Zen CPU families (Family 17h and 18h and 19h and 1Ah)"; `1Ah` present in v6.6 and later, absent in v6.1 |
| Result | **match**, with the kernel claim checked against the source at both tags rather than assumed |

## The invariant behind every row

`every_claim_agrees_with_the_captured_page` walks all 149 claims in
`data/claims.tsv` and checks each one against the capture its `source` column
names:

- a `supported` / `partial` claim must be a name AMD lists for that release;
- an `unsupported` claim must not be listed (or, for the system requirements
  page, must carry `❌` / `⚠️` there);
- a claim whose source is not one of the known pages fails the test.

If someone edits a TSV by hand and gets a row wrong, `cargo test` fails.

## What this record does *not* cover

- No AMD GPU was available, so no sensor value here comes from silicon. The
  sensor path is verified against fixtures (`fixtures/sysfs/`), described in
  the README.
- The Windows binary was cross-compiled and its parsers tested; it has not been
  executed on Windows.
- ROCm's own runtime behaviour (whether `hipcc` actually runs on a card) is
  AMD's to verify, not miyar's. miyar reports what AMD documents.

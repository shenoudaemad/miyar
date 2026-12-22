# miyar (مِعيار)

An open control panel for AMD hardware on Linux and Windows, in one small Rust
binary.

`miyar` is Arabic for *criterion* / *gauge*: the thing you measure against.
The name is the point. The tool answers one question well — **does AMD support
my card, and on what?** — and reports the machine honestly, including the
cases where the answer is "no" or "I cannot read that here".

```console
$ miyar compat "rx 7900 xtx"
  AMD Radeon RX 7900 XTX
  GPU · RDNA3 · gfx1100

  AMD support records
    6.3.4   supported    Radeon Software 22.04 24.04
    7.2.1   supported    Radeon Software 22.04 24.04 25.10
    10.2.0  supported    amdgpu 31.70.1 31.70.0 …

  why: AMD system requirements table, current release
  sources: AMD ROCm 6.3.4 Radeon matrix, AMD ROCm 7.2.1 Radeon matrix, AMD ROCm system requirements

  ROCm 10.2.0: SUPPORTED
```

It is not a replacement for AMD Adrenalin or Ryzen Master, and the README says
so again at the bottom with a list of what is missing. What it does better than
either: it tells you *why* a part is or is not supported, cites the AMD page,
and works the same on both operating systems from the same source.

## What it does

| Command | What you get |
| --- | --- |
| `miyar compat <model>` | Supported / not supported / not a ROCm target, per ROCm release, with the amdgpu driver requirement and the AMD page it came from. GPUs and CPUs. |
| `miyar sensors` | Live clocks, temperatures (edge / junction / mem), power, fan, load and CPU thermal from `sysfs` and `hwmon`. |
| `miyar report` | Machine state: what the hardware is, whether AMD supports it, and what is limiting it right now (power cap, thermals, manual perf level, PCIe link, CPU frequency driver). Text or `--json`. |
| `miyar matrix` | The whole database as a table. |
| `miyar sources` | Every AMD page the data came from. |
| `miyar fixtures` | Write the sample sysfs trees the sensor tests use, so `miyar report --root <dir>` can be tried without AMD hardware. |

## Screenshots

Real output, captured from the released binary:

**Compatibility lookup** — a card that is supported in every release checked:

![miyar compat on a Radeon RX 7900 XTX](docs/images/compat-lookup.png)

**The matrix** — generated from the same TSV files the binary embeds, so the
picture cannot drift from the answers:

![ROCm support matrix](docs/images/compat-matrix.png)

**Report on this machine** — the build machine is a real AMD EPYC 9655 (Zen 5)
in a container with no Radeon card and no `hwmon`. miyar says exactly that
instead of inventing numbers:

![miyar report on the build machine](docs/images/report-this-machine.png)

**Sensors against the sysfs fixture** — there is no AMD GPU here, so the sensor
path is shown on the fixture tree it is tested with. This image is *not* real
hardware, and the window title says so:

![miyar sensors on the fixture](docs/images/sensors-fixture.png)

## Install

Releases are single static-ish binaries, no runtime dependencies:

- Linux x86_64: `miyar-0.1.0-x86_64-linux.tar.gz`
- Windows x86_64: `miyar-0.1.0-x86_64-windows.zip` (plain `miyar.exe`, no
  installer, no driver)

```console
$ tar xzf miyar-0.1.0-x86_64-linux.tar.gz
$ ./miyar report
```

From source (no dependencies, so no network needed after the toolchain):

```console
$ cargo build --release          # Linux
$ cargo test                     # 20 tests
```

Cross-compiling the Windows binary from Linux needs the MinGW runtime for the
`windows-gnu` target (`rustup target add x86_64-pc-windows-gnu`, plus either
`mingw-w64` installed, or Rust's own `rust-mingw` component with
`-C link-self-contained=yes`):

```console
$ rustup target add x86_64-pc-windows-gnu
$ cargo build --release --target x86_64-pc-windows-gnu
```

Trying the sensor path without AMD hardware:

```console
$ ./miyar fixtures --root /tmp/miyar-fixtures
$ ./miyar report --root /tmp/miyar-fixtures/rx7800xt_5600x_constrained
```

## How the compatibility data is built

Nothing in the database is typed in from memory. The pipeline is:

```
data/snapshots/amd-pages.json  raw captures of AMD's pages (17 pages, untouched)
        │  tools/build_compat_db.py
        ├─ data/products.tsv  one row per product: arch, gfx target, platform, source URL
        ├─ data/claims.tsv    one row per (product, ROCm release): status, driver, note, source URL
        └─ data/snapshots/*.txt   the exact support lists the rows are derived from
                │
                └─ src/compat.rs  include_str! at build time
```

The pages, captured 2026-12-22:

| Page | Used for |
| --- | --- |
| [ROCm 6.3.4 Radeon support matrix](https://rocm.docs.amd.com/projects/radeon-ryzen/en/docs-6.3.4/docs/compatibility/native_linux/native_linux_compatibility.html) | Radeon support at 6.3.4 |
| [ROCm 7.2.1 Radeon support matrix](https://rocm.docs.amd.com/projects/radeon-ryzen/en/latest/docs/compatibility/compatibilityrad/native_linux/native_linux_compatibility.html) | Radeon support at 7.2.1, Radeon Software for Linux versions |
| [ROCm 7.2.1 Ryzen support matrix](https://rocm.docs.amd.com/projects/radeon-ryzen/en/latest/docs/compatibility/compatibilityryz/native_linux/native_linux_compatibility.html) | which Ryzen APUs ROCm supports, and at which `gfx` target |
| [ROCm 10.2.0 compatibility matrix](https://rocmdocs.amd.com/en/latest/compatibility/compatibility-matrix.html) | amdgpu driver versions, Adrenalin version, Windows version |
| [ROCm system requirements (Linux)](https://rocm.docs.amd.com/projects/install-on-linux/en/develop/reference/system-requirements.html) | per-product support with AMD's own ✅ / ⚠️ / ❌ marks |
| [AMD GPU specifications](https://rocm.docs.amd.com/en/latest/reference/gpu-specs.html) | architecture and LLVM target per product |
| [AMD Socket AM5](https://www.amd.com/en/products/processors/chipsets/am5.html) / [AM4](https://www.amd.com/en/products/processors/chipsets/am4.html) chipsets | which chipsets pair with which Ryzen generation |
| [AMD EPYC 9655](https://www.amd.com/en/products/processors/server/epyc/9005-series/amd-epyc-9655.html) | SP5 platform facts |
| [kernel: k10temp](https://docs.kernel.org/hwmon/k10temp.html), [amdgpu thermal](https://docs.kernel.org/gpu/amdgpu/thermal.html), [amd-pstate](https://docs.kernel.org/admin-guide/pm/amd-pstate.html) | which kernel drivers a Ryzen needs, and the sysfs files the sensor reader uses |

Two caveats, stated rather than hidden:

- AMD's "system requirements" page does not print its own ROCm version. It is
  the page the 10.2.0 matrix links to as current, and its product list matches
  the 10.2.0 series rows, so rows from it are labelled `10.2.0`. The capture
  date is in `data/snapshots/rocm-10.2.0-system-requirements.txt`.
- Ryzen CPU rows are family-level (Zen 5 desktop, Zen 4, Zen 3, …) with SKU
  aliases for lookup convenience. The kernel and chipset facts are per family;
  the SKU list is not an AMD claim.

### Verification, case by case

`tests/compat_cases.rs` re-checks the database against the captured page text
on every `cargo test`, and `every_claim_agrees_with_the_captured_page` asserts
the invariant for all 149 claims: a "supported" row must be a product AMD lists
for that release, and an "unsupported" row must not be. The named cases:

| # | Product | Claim | AMD's page |
| --- | --- | --- | --- |
| 1 | Radeon RX 7900 XTX | supported in 6.3.4, 7.2.1, 10.2.0 | listed in all three support lists |
| 2 | Radeon RX 7800 XT | **not** supported in 6.3.4, supported in 7.2.1 | absent from the 6.3.4 list, present in 7.2.1 |
| 3 | Radeon PRO VII | not supported | `❌` in the system requirements table, `gfx906` |
| 4 | Radeon RX 9050 | documented, but not supported | in AMD's GPU specs, absent from the supported table |
| 5 | Ryzen AI Max+ 395 | supported (ROCm on Ryzen) | listed for ROCm 7.2.1, `gfx1151` |
| 6 | Ryzen 9 9950X | not a ROCm target | ROCm on Ryzen covers the APUs in its matrix only |

Details and the exact strings compared are in [docs/VERIFICATION.md](docs/VERIFICATION.md).

## What is actually tested, and what is not

Tested, on every build (`cargo test`, 20 tests):

- Compatibility lookups, name resolution (`rx 7900 xtx`, `7900xtx`, kernel
  names like `Navi 31 [Radeon RX 7900 XTX]`, `AMD Ryzen 9 9950X 16-Core
  Processor`), and the full database against AMD's captured pages.
- The sensor readers, against three sysfs trees the crate writes itself
  (`miyar fixtures`): a healthy RX 7900 XTX + Ryzen 9 9950X, a constrained
  RX 7800 XT + Ryzen 5 5600X (capped power, hot, manual perf level,
  downgraded PCIe link, `acpi-cpufreq`), and a machine with no AMD hardware at
  all. The trees follow the documented file names and units; they are not a
  capture from silicon. Anyone can write the same trees and try the sensor
  path without the hardware:
- Limit detection, including that a healthy machine produces no warnings and
  that a missing sysfs root does not panic.
- The Windows CSV parsers, against the output shape of `Get-CimInstance`
  piped through `ConvertTo-Csv`.

**Not tested, and this matters:**

- **No AMD GPU exists in the build environment.** The sensor code has never
  read a real `amdgpu` hwmon device. It is written against the kernel
  documentation and verified on fixtures. Treat `miyar sensors` as
  fixture-verified, not hardware-verified.
- **The Windows binary has never been run on Windows.** It cross-compiles to a
  PE32+ executable and its parsers are tested, but no one has executed it on a
  Windows machine. The Windows side is the smaller one on purpose (see below).
- The compatibility database covers the products AMD lists in the pages above.
  A card that appears in none of them gets "no match", not a guess.

## Windows: what works there, and what honestly cannot

On Windows, `miyar compat` and `miyar report` work: device identity, driver
version and CPU facts are read through WMI/CIM (`Get-CimInstance
Win32_VideoController`, `Win32_Processor`, `Win32_OperatingSystem`), which needs
no driver and no elevation.

`miyar sensors` on Windows reports that it has nothing to read, and why:
clocks, power, fan and temperature are only exposed through AMD's ADLX/ADL
SDKs, which are proprietary and not redistributable, or through a kernel
driver. miyar ships neither. It does not print placeholder numbers.

## Where this is weaker than Adrenalin and Ryzen Master

Deliberately, and in public:

- **No overclocking or undervolting writes.** `pp_od_clk_voltage` is read-only
  in miyar; Adrenalin and Ryzen Master write it. Writing clocks from a tool
  with no hardware to test on is how people lose a card.
- **No fan curves.** `fan1_input` is read; `pwm1` control is not exposed.
- **No Windows sensors** (see above), and no Windows driver installation.
- **No GUI.** Terminal only. No tray icon, no overlay, no game profiles.
- **No driver or ROCm installation.** miyar tells you what version AMD lists;
  it does not install anything.
- **No per-game tuning, no recording, no streaming, no telemetry dashboard.**
- **Compatibility data is a snapshot, not a live feed.** It was captured on
  2026-12-22 and covers three ROCm releases. AMD publishes new matrices; miyar
  does not poll them.
- **No 3D/Vulkan/OpenCL feature detection.** `vulkaninfo` and `clinfo` do that
  better.
- **Windows coverage is shallow by design**, because the honest cross-platform
  part is the compatibility database and the CPU/device identity, not a fake
  sensor panel.

What miyar adds that neither AMD tool does: a documented, testable answer to
"is my exact card supported by this ROCm release, and which driver does that
need", on Linux and Windows, with the source URL attached.

## Data model

`data/products.tsv` (10 columns): `kind, family, name, arch, gfx, igpu,
platform, aliases, notes, source`.

`data/claims.tsv` (6 columns): `product, rocm, status, driver, note, source`,
where `status` is one of `supported`, `unsupported`, `partial`, `not-a-target`.

Statuses mean exactly what AMD's own table means by them, and `not-a-target`
is miyar's own label for hardware that ROCm does not target at all (a desktop
CPU, for example).

## License

MIT. See [LICENSE](LICENSE).

AMD, Radeon, Ryzen, Instinct, ROCm and Adrenalin are trademarks of Advanced
Micro Devices, Inc. miyar is an independent project, not affiliated with or
endorsed by AMD.

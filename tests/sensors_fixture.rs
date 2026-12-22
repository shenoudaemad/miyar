//! Sensor and report tests.
//!
//! There is no AMD GPU in the machine that built this project, so these tests
//! run against sysfs fixtures written by tools/make_fixtures.py. The fixtures
//! copy the file names, units and value ranges the kernel documents for
//! amdgpu (Documentation/gpu/amdgpu/thermal.rst) and k10temp. What is proven
//! here is that the readers parse those interfaces correctly; what is *not*
//! proven is behaviour against real silicon. README says so too.

use miyar::compat::Db;
use miyar::fixtures;
use miyar::linux_sysfs::{collect, parse_dpm_table};
use miyar::report::{build, Level};
use std::path::{Path, PathBuf};
use std::sync::Once;

/// The fixture trees are written by the crate itself (`miyar fixtures`), so the
/// test data cannot drift from what users get. `Once` matters: the tests in this
/// binary run in parallel, and without it one thread can read the tree while
/// another is still writing it.
static FIXTURES: Once = Once::new();

fn fixture(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("miyar-fixtures-{}", std::process::id()));
    FIXTURES.call_once(|| {
        fixtures::write_all(&base).expect("write fixtures");
    });
    base.join(name)
}

#[test]
fn dpm_table_parsing_follows_the_documented_format() {
    let table = "0: 500Mhz\n1: 1500Mhz\n2: 2100Mhz\n3: 2400Mhz *\n";
    let parsed = parse_dpm_table(table);
    assert_eq!(parsed.len(), 4);
    assert_eq!(parsed[0], (0, 500, false));
    assert_eq!(parsed[3], (3, 2400, true));
}

#[test]
fn reads_a_radeon_gpu_and_ryzen_cpu_from_sysfs() {
    let snap = collect(&fixture("rx7900xtx_9950x"));
    assert_eq!(snap.gpus.len(), 1, "one AMD GPU expected");
    let gpu = &snap.gpus[0];
    assert_eq!(gpu.name.as_deref(), Some("Navi 31 [Radeon RX 7900 XTX]"));
    assert_eq!(gpu.temp_edge_c, Some(47.0));
    assert_eq!(gpu.temp_junction_c, Some(52.0));
    assert_eq!(gpu.temp_mem_c, Some(48.0));
    assert_eq!(gpu.temp_crit_c, Some(100.0));
    assert_eq!(gpu.power_avg_w, Some(52.0));
    assert_eq!(gpu.power_cap_w, Some(339.0));
    assert_eq!(gpu.power_cap_max_w, Some(400.0));
    assert_eq!(gpu.fan_rpm, Some(1420));
    assert_eq!(gpu.sclk_mhz, Some(2400));
    assert_eq!(gpu.sclk_max_mhz, Some(2400));
    assert_eq!(gpu.mclk_mhz, Some(1250));
    assert_eq!(gpu.gfx_busy_pct, Some(87.0));
    assert_eq!(gpu.mem_busy_pct, Some(41.0));
    assert_eq!(gpu.perf_level.as_deref(), Some("auto"));
    assert_eq!(gpu.vram_total_bytes, Some(25753026560));
    assert!(gpu.sensors_readable);

    assert_eq!(snap.cpu.model.as_deref(), Some("AMD Ryzen 9 9950X 16-Core Processor"));
    assert_eq!(snap.cpu.vendor.as_deref(), Some("AuthenticAMD"));
    assert_eq!(snap.cpu.threads, Some(32));
    assert_eq!(snap.cpu.tctl_c, Some(63.5));
    assert_eq!(snap.cpu.tccd_c, vec![58.0, 59.25]);
    assert_eq!(snap.cpu.scaling_driver.as_deref(), Some("amd-pstate-epp"));
    assert_eq!(snap.cpu.cur_mhz, Some(4200));
    assert_eq!(snap.cpu.max_mhz, Some(5700));
    assert_eq!(snap.cpu.amd_pstate_status.as_deref(), Some("active"));
    assert!(snap.cpu.thermal_driver_seen);
}

#[test]
fn a_healthy_machine_reports_no_limits() {
    let snap = collect(&fixture("rx7900xtx_9950x"));
    let db = Db::load();
    let rep = build(snap, &db);
    let warnings: Vec<&str> = rep
        .findings
        .iter()
        .filter(|f| f.level == Level::Warn)
        .map(|f| f.title.as_str())
        .collect();
    assert!(warnings.is_empty(), "unexpected warnings: {:?}", warnings);

    let verdict = &rep.gpu[0].1;
    assert!(verdict.is_some());
    let v = verdict.as_ref().unwrap();
    assert_eq!(v.product, "AMD Radeon RX 7900 XTX");
    assert_eq!(v.status, miyar::compat::Status::Supported);
    assert_eq!(v.rocm, "10.2.0");
}

#[test]
fn a_constrained_machine_gets_every_limit_named() {
    let snap = collect(&fixture("rx7800xt_5600x_constrained"));
    let db = Db::load();
    let rep = build(snap, &db);
    let titles: Vec<&str> = rep
        .findings
        .iter()
        .filter(|f| f.level == Level::Warn)
        .map(|f| f.title.as_str())
        .collect();
    for expected in ["power limit", "thermal", "perf level", "pcie link", "cpu freq"] {
        assert!(titles.contains(&expected), "missing finding {:?} in {:?}", expected, titles);
    }
    let power = rep
        .findings
        .iter()
        .find(|f| f.title == "power limit")
        .unwrap();
    assert!(power.detail.contains("200 W"));
    assert!(power.detail.contains("263 W"));
}

#[test]
fn a_machine_without_amd_hardware_says_so_and_does_not_fail() {
    let snap = collect(&fixture("no_amd"));
    assert!(snap.gpus.is_empty());
    assert_eq!(snap.non_amd_gpus, 1);
    assert!(snap.notes.iter().any(|n| n.contains("k10temp")));
    let db = Db::load();
    let rep = build(snap, &db);
    assert!(rep.gpu.is_empty());
    // the Intel CPU must not be reported as a Ryzen
    assert!(rep.cpu.is_none());
    let vendor_note = rep
        .findings
        .iter()
        .find(|f| f.title == "cpu vendor")
        .expect("should mention the non-AMD CPU");
    assert!(vendor_note.detail.contains("not an AMD CPU"));
}

#[test]
fn a_missing_sysfs_root_is_handled() {
    let snap = collect(Path::new("/nonexistent-root-for-miyar"));
    assert!(snap.gpus.is_empty());
    assert!(!snap.notes.is_empty());
    let db = Db::load();
    let _ = build(snap, &db); // must not panic
}

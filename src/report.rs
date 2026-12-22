//! Machine report: what the hardware is, whether AMD supports it, and what is
//! holding it back right now.

use crate::compat::{Db, Kind, Status};
use crate::json::{obj, J};
use crate::model::{GpuSample, Snapshot};
use crate::style::Style;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    Info,
    Warn,
}

pub struct Finding {
    pub level: Level,
    pub title: String,
    pub detail: String,
}

pub struct GpuVerdict {
    pub product: String,
    pub arch: String,
    pub rocm: String,
    pub status: Status,
    pub driver: String,
    pub source: String,
}

pub struct CpuVerdict {
    pub product: String,
    pub arch: String,
    pub rocm: String,
    pub status: Status,
    pub note: String,
    pub source: String,
}

pub struct Report {
    pub snap: Snapshot,
    pub gpu: Vec<(GpuSample, Option<GpuVerdict>)>,
    pub cpu: Option<CpuVerdict>,
    pub findings: Vec<Finding>,
}

/// Word-wrap a detail line so findings stay readable in an 80-120 column
/// terminal instead of running off the edge.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if current.is_empty() {
            current.push_str(word);
        } else if current.chars().count() + 1 + word.chars().count() <= width {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(std::mem::take(&mut current));
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn finding(level: Level, title: &str, detail: &str) -> Finding {
    Finding {
        level,
        title: title.to_string(),
        detail: detail.to_string(),
    }
}

fn pct(part: f64, whole: f64) -> f64 {
    if whole <= 0.0 {
        0.0
    } else {
        part / whole * 100.0
    }
}

pub fn build(snap: Snapshot, db: &Db) -> Report {
    let mut findings: Vec<Finding> = Vec::new();

    for note in &snap.notes {
        findings.push(finding(Level::Info, "environment", note));
    }

    let mut gpu_rows: Vec<(GpuSample, Option<GpuVerdict>)> = Vec::new();
    for gpu in &snap.gpus {
        // ---- what AMD documents about this card ------------------------
        let mut verdict = None;
        if let Some(raw) = &gpu.name {
            let clean = crate::compat::name_from_kernel(raw);
            if let Some(hit) = db.find(&clean, 1).into_iter().next() {
                if hit.product.kind == Kind::Gpu {
                    let newest = db.newest(hit.product);
                    verdict = Some(GpuVerdict {
                        product: hit.product.name.clone(),
                        arch: hit.product.arch.clone(),
                        rocm: newest.map(|c| c.rocm.clone()).unwrap_or_default(),
                        status: newest.map(|c| c.status).unwrap_or(Status::Unsupported),
                        driver: newest.map(|c| c.driver.clone()).unwrap_or_default(),
                        source: newest.map(|c| c.source.clone()).unwrap_or_default(),
                    });
                }
            }
        }
        if gpu.name.is_none() {
            findings.push(finding(
                Level::Info,
                "gpu name",
                "the driver exposes no product_name for this card; only PCI data is available",
            ));
        }
        if !gpu.sensors_readable {
            findings.push(finding(
                Level::Warn,
                "sensors",
                "amdgpu hwmon values are not readable (permissions, container or no driver bound)",
            ));
        }

        // ---- what limits it right now ----------------------------------
        if let (Some(cap), Some(max)) = (gpu.power_cap_w, gpu.power_cap_max_w) {
            if max > 0.0 {
                let p = pct(cap, max);
                if p < 80.0 {
                    findings.push(finding(
                        Level::Warn,
                        "power limit",
                        &format!(
                            "power cap is {:.0} W of a {:.0} W maximum ({:.0}%)",
                            cap, max, p
                        ),
                    ));
                } else {
                    findings.push(finding(
                        Level::Ok,
                        "power limit",
                        &format!("power cap {:.0} W of {:.0} W maximum", cap, max),
                    ));
                }
            }
        }
        if let (Some(temp), Some(crit)) = (gpu.temp_junction_c.or(gpu.temp_edge_c), gpu.temp_crit_c) {
            if temp > crit - 10.0 {
                findings.push(finding(
                    Level::Warn,
                    "thermal",
                    &format!(
                        "{:.0} °C junction is {:.0} °C below the {:.0} °C limit",
                        temp,
                        crit - temp,
                        crit
                    ),
                ));
            }
        }
        if let Some(level) = &gpu.perf_level {
            if level != "auto" {
                findings.push(finding(
                    Level::Warn,
                    "perf level",
                    &format!("power_dpm_force_performance_level={} (not auto)", level),
                ));
            }
        }
        if let (Some(cur), Some(max)) = (&gpu.pcie_current, &gpu.pcie_max) {
            if cur != max {
                findings.push(finding(
                    Level::Warn,
                    "pcie link",
                    &format!("link is {} but the slot supports {}", cur, max),
                ));
            }
        }
        gpu_rows.push((gpu.clone(), verdict));
    }

    // ---- CPU -----------------------------------------------------------
    let mut cpu_verdict = None;
    if let Some(model) = &snap.cpu.model {
        if let Some(hit) = db.find(model, 1).into_iter().next() {
            if hit.product.kind == Kind::Cpu {
                let newest = db.newest(hit.product);
                let claim = db.claims_for(&hit.product.name).into_iter().next();
                cpu_verdict = Some(CpuVerdict {
                    product: hit.product.name.clone(),
                    arch: hit.product.arch.clone(),
                    rocm: newest.map(|c| c.rocm.clone()).unwrap_or_default(),
                    status: newest.map(|c| c.status).unwrap_or(Status::NotATarget),
                    note: claim.map(|c| c.note.clone()).unwrap_or_default(),
                    source: claim.map(|c| c.source.clone()).unwrap_or_default(),
                });
            }
        }
    }
    let is_amd_cpu = snap
        .cpu
        .vendor
        .as_deref()
        .map(|v| v.eq_ignore_ascii_case("AuthenticAMD"))
        .unwrap_or(false);
    if snap.cpu.vendor.is_some() && !is_amd_cpu {
        findings.push(finding(
            Level::Info,
            "cpu vendor",
            &format!(
                "{} is not an AMD CPU; the Ryzen notes do not apply",
                snap.cpu.vendor.clone().unwrap_or_default()
            ),
        ));
    }
    if is_amd_cpu {
        match &snap.cpu.scaling_driver {
            Some(drv) if !drv.starts_with("amd-pstate") => findings.push(finding(
                Level::Warn,
                "cpu freq",
                &format!(
                    "cpufreq driver is {}; amd_pstate is the CPPC driver the kernel documents for Zen",
                    drv
                ),
            )),
            Some(drv) => findings.push(finding(Level::Ok, "cpu freq", &format!("cpufreq driver {}", drv))),
            None => findings.push(finding(
                Level::Info,
                "cpu freq",
                "no cpufreq interface exposed here (container or VM without CPU frequency control)",
            )),
        }
    }
    if let Some(drv_ver) = &snap.amdgpu_module_version {
        let major = drv_ver.split('.').next().and_then(|m| m.parse::<u32>().ok()).unwrap_or(0);
        if major < 20 {
            findings.push(finding(
                Level::Info,
                "driver",
                &format!(
                    "in-kernel amdgpu {} (the kernel module version). AMD's ROCm packaging lists \
                     amdgpu 31.x, a separately packaged driver, so the two numbers are not comparable",
                    drv_ver
                ),
            ));
        }
    }

    Report {
        snap,
        gpu: gpu_rows,
        cpu: cpu_verdict,
        findings,
    }
}

fn opt<T: std::fmt::Display>(v: Option<T>, unit: &str, decimals: usize) -> String {
    match v {
        Some(x) => format!("{:.*}{}", decimals, x, unit),
        None => "n/a".to_string(),
    }
}

pub fn print_text(r: &Report, st: &Style) {
    let s = &r.snap;
    let mut header = String::from("miyar report");
    if let Some(os) = &s.os {
        header.push_str(" · ");
        header.push_str(os);
    }
    if let Some(k) = &s.kernel {
        header.push_str(&format!(" · kernel {}", k));
    } else {
        header.push_str(" · Windows");
    }
    println!("{}", st.title(&header));
    println!("{}", st.dim(&"─".repeat(header.chars().count().min(78))));

    // GPU
    println!();
    println!("{}", st.bold("GPU"));
    if r.gpu.is_empty() {
        if s.non_amd_gpus > 0 {
            println!(
                "  {}",
                st.warn(&format!(
                    "no AMD GPU: {} non-AMD display controller(s) found, no Radeon device",
                    s.non_amd_gpus
                ))
            );
        } else {
            println!("  {}", st.warn("no AMD GPU detected on this machine"));
            println!(
                "  {}",
                st.dim("amdgpu sensors need a bound Radeon device; nothing to read here")
            );
        }
    }
    for (gpu, verdict) in &r.gpu {
        let name = gpu.name.clone().unwrap_or_else(|| "(unknown Radeon)".to_string());
        println!("  {}", st.bold(&name));
        if let Some(v) = verdict {
            let status = v.status.paint(st);
            println!(
                "  {:<12} {} · {} · {}",
                st.dim("model"),
                v.product,
                v.arch,
                if v.rocm.is_empty() {
                    format!("ROCm: {}", status)
                } else {
                    format!("ROCm {}: {}", v.rocm, status)
                }
            );
            if !v.driver.is_empty() {
                println!(
                    "  {:<12} {}",
                    st.dim("driver req"),
                    crate::compat::short_driver(&v.driver)
                );
            }
        } else {
            println!("  {:<12} {}", st.dim("model"), st.dim("not in the compatibility database"));
        }
        println!(
            "  {:<12} edge {} · junction {} · mem {}",
            st.dim("temp"),
            opt(gpu.temp_edge_c, " °C", 0),
            opt(gpu.temp_junction_c, " °C", 0),
            opt(gpu.temp_mem_c, " °C", 0)
        );
        println!(
            "  {:<12} {} · cap {} of {}",
            st.dim("power"),
            opt(gpu.power_avg_w, " W", 0),
            opt(gpu.power_cap_w, " W", 0),
            opt(gpu.power_cap_max_w, " W", 0)
        );
        println!(
            "  {:<12} {} · busy {} · mem busy {} · fan {}",
            st.dim("clocks"),
            match (gpu.sclk_mhz, gpu.sclk_max_mhz) {
                (Some(c), Some(m)) => format!("{} MHz of {} MHz", c, m),
                (Some(c), None) => format!("{} MHz", c),
                _ => "n/a".to_string(),
            },
            opt(gpu.gfx_busy_pct, "%", 0),
            opt(gpu.mem_busy_pct, "%", 0),
            opt(gpu.fan_rpm, " rpm", 0)
        );
        if let Some(ver) = &gpu.driver_version {
            println!(
                "  {:<12} amdgpu {} · vbios {}",
                st.dim("driver"),
                ver,
                gpu.vbios.clone().unwrap_or_else(|| "n/a".to_string())
            );
        }
    }

    // CPU
    println!();
    println!("{}", st.bold("CPU"));
    if let Some(model) = &s.cpu.model {
        println!("  {}", model);
    } else {
        println!("  {}", st.dim("(no /proc/cpuinfo)"));
    }
    if let Some(c) = &r.cpu {
        println!(
            "  {:<12} {} · {} · {}",
            st.dim("model"),
            c.product,
            c.arch,
            if c.rocm.is_empty() || c.rocm == "all" {
                format!("ROCm: {}", c.status.paint(st))
            } else {
                format!("ROCm {}: {}", c.rocm, c.status.paint(st))
            }
        );
        if !c.note.is_empty() {
            println!("  {:<12} {}", st.dim("note"), st.dim(&c.note));
        }
    }
    let ccd = if s.cpu.tccd_c.is_empty() {
        String::new()
    } else {
        format!(
            " · CCD {}",
            s.cpu.tccd_c.iter().map(|v| format!("{:.0} °C", v)).collect::<Vec<_>>().join(" / ")
        )
    };
    println!(
        "  {:<12} {}{}",
        st.dim("thermal"),
        match s.cpu.tctl_c {
            Some(v) => format!("Tctl {:.0} °C", v),
            None => "not exposed".to_string(),
        },
        ccd
    );
    println!(
        "  {:<12} driver {} · governor {} · {} MHz of {} MHz",
        st.dim("cpufreq"),
        s.cpu.scaling_driver.clone().unwrap_or_else(|| "n/a".to_string()),
        s.cpu.governor.clone().unwrap_or_else(|| "n/a".to_string()),
        s.cpu.cur_mhz.map(|v| v.to_string()).unwrap_or_else(|| "n/a".to_string()),
        s.cpu.max_mhz.map(|v| v.to_string()).unwrap_or_else(|| "n/a".to_string())
    );
    if let Some(epp) = &s.cpu.epp {
        println!("  {:<12} {}", st.dim("epp"), epp);
    }

    // Findings
    println!();
    println!("{}", st.bold("What is limited"));
    if r.findings.is_empty() {
        println!("  {}", st.ok("nothing flagged"));
    }
    for f in &r.findings {
        let mark = match f.level {
            Level::Ok => st.ok("ok"),
            Level::Info => st.note("info"),
            Level::Warn => st.warn("warn"),
        };
        for (i, line) in wrap(&f.detail, 74).iter().enumerate() {
            if i == 0 {
                println!("  {:<6} {:<14} {}", mark, f.title, line);
            } else {
                println!("  {:<6} {:<14} {}", "", "", line);
            }
        }
    }
    println!();
}

pub fn to_json(r: &Report) -> J {
    let s = &r.snap;
    let gpus: Vec<J> = r
        .gpu
        .iter()
        .map(|(gpu, verdict)| {
            obj(vec![
                ("card", J::str(&gpu.card)),
                ("name", J::opt_str(&gpu.name)),
                ("pci_id", J::opt_str(&gpu.pci_id)),
                ("driver", J::opt_str(&gpu.driver)),
                ("driver_version", J::opt_str(&gpu.driver_version)),
                ("vbios", J::opt_str(&gpu.vbios)),
                ("temp_edge_c", J::opt_num(gpu.temp_edge_c)),
                ("temp_junction_c", J::opt_num(gpu.temp_junction_c)),
                ("temp_mem_c", J::opt_num(gpu.temp_mem_c)),
                ("temp_crit_c", J::opt_num(gpu.temp_crit_c)),
                ("power_avg_w", J::opt_num(gpu.power_avg_w)),
                ("power_cap_w", J::opt_num(gpu.power_cap_w)),
                ("power_cap_max_w", J::opt_num(gpu.power_cap_max_w)),
                ("fan_rpm", J::opt_int(gpu.fan_rpm)),
                ("sclk_mhz", J::opt_int(gpu.sclk_mhz)),
                ("sclk_max_mhz", J::opt_int(gpu.sclk_max_mhz)),
                ("mclk_mhz", J::opt_int(gpu.mclk_mhz)),
                ("gfx_busy_pct", J::opt_num(gpu.gfx_busy_pct)),
                ("mem_busy_pct", J::opt_num(gpu.mem_busy_pct)),
                ("perf_level", J::opt_str(&gpu.perf_level)),
                ("vram_total_bytes", J::opt_int(gpu.vram_total_bytes)),
                ("pcie_current", J::opt_str(&gpu.pcie_current)),
                ("pcie_max", J::opt_str(&gpu.pcie_max)),
                ("sensors_readable", J::Bool(gpu.sensors_readable)),
                (
                    "compat",
                    match verdict {
                        Some(v) => obj(vec![
                            ("product", J::str(&v.product)),
                            ("arch", J::str(&v.arch)),
                            ("rocm", J::str(&v.rocm)),
                            ("status", J::str(v.status.as_str())),
                            ("driver", J::str(&v.driver)),
                            ("source", J::str(&v.source)),
                        ]),
                        None => J::Null,
                    },
                ),
            ])
        })
        .collect();

    let findings: Vec<J> = r
        .findings
        .iter()
        .map(|f| {
            obj(vec![
                (
                    "level",
                    J::str(match f.level {
                        Level::Ok => "ok",
                        Level::Info => "info",
                        Level::Warn => "warn",
                    }),
                ),
                ("title", J::str(&f.title)),
                ("detail", J::str(&f.detail)),
            ])
        })
        .collect();

    obj(vec![
        (
            "platform",
            J::str(match s.platform {
                crate::model::Platform::Linux => "linux",
                crate::model::Platform::Windows => "windows",
            }),
        ),
        ("root", J::str(&s.root)),
        ("os", J::opt_str(&s.os)),
        ("kernel", J::opt_str(&s.kernel)),
        ("amdgpu_module_version", J::opt_str(&s.amdgpu_module_version)),
        ("gpus", J::Arr(gpus)),
        ("non_amd_gpus", J::Int(s.non_amd_gpus as i64)),
        (
            "cpu",
            obj(vec![
                ("vendor", J::opt_str(&s.cpu.vendor)),
                ("model", J::opt_str(&s.cpu.model)),
                ("threads", J::opt_int(s.cpu.threads.map(|v| v as u64))),
                ("tctl_c", J::opt_num(s.cpu.tctl_c)),
                (
                    "tccd_c",
                    J::Arr(s.cpu.tccd_c.iter().map(|v| J::Num(*v)).collect()),
                ),
                ("scaling_driver", J::opt_str(&s.cpu.scaling_driver)),
                ("governor", J::opt_str(&s.cpu.governor)),
                ("cur_mhz", J::opt_int(s.cpu.cur_mhz)),
                ("min_mhz", J::opt_int(s.cpu.min_mhz)),
                ("max_mhz", J::opt_int(s.cpu.max_mhz)),
                ("epp", J::opt_str(&s.cpu.epp)),
                ("amd_pstate_status", J::opt_str(&s.cpu.amd_pstate_status)),
                ("thermal_driver_seen", J::Bool(s.cpu.thermal_driver_seen)),
                (
                    "compat",
                    match &r.cpu {
                        Some(c) => obj(vec![
                            ("product", J::str(&c.product)),
                            ("arch", J::str(&c.arch)),
                            ("rocm", J::str(&c.rocm)),
                            ("status", J::str(c.status.as_str())),
                            ("note", J::str(&c.note)),
                            ("source", J::str(&c.source)),
                        ]),
                        None => J::Null,
                    },
                ),
            ]),
        ),
        ("findings", J::Arr(findings)),
        ("notes", J::Arr(s.notes.iter().map(|n| J::str(n)).collect())),
    ])
}

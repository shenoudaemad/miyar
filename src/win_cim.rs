//! Windows reader.
//!
//! miyar does not ship or link a kernel driver, and AMD's ADLX/ADL sensor
//! SDKs are proprietary and not redistributable, so on Windows miyar reads
//! what Windows itself documents: device identity, driver version and CPU
//! facts through WMI/CIM (the `Get-CimInstance` cmdlets). Clocks, power and
//! temperatures are *not* available that way; miyar says so instead of
//! printing numbers it cannot read.
//!
//! The CSV parsers below are plain functions so the Linux test suite can run
//! them against captured CIM output.

#![allow(dead_code)]

use crate::model::{CpuSample, GpuSample};
#[cfg(windows)]
use crate::model::{Platform, Snapshot};

/// Minimal RFC-4180 style CSV reader (quoted fields, doubled quotes).
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                row.push(std::mem::take(&mut field));
            }
            '\r' => {}
            '\n' if !in_quotes => {
                row.push(std::mem::take(&mut field));
                if row.iter().any(|f| !f.trim().is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if row.iter().any(|f| !f.trim().is_empty()) {
            rows.push(row);
        }
    }
    rows
}

fn column(header: &[String], name: &str) -> Option<usize> {
    header
        .iter()
        .position(|h| h.trim().eq_ignore_ascii_case(name))
}

/// Turn `Get-CimInstance Win32_VideoController | Select-Object Name,
/// DriverVersion,PNPDeviceID | ConvertTo-Csv` output into GPU samples.
pub fn gpus_from_csv(text: &str) -> (Vec<GpuSample>, usize) {
    let rows = parse_csv(text);
    let mut gpus = Vec::new();
    let mut others = 0usize;
    if rows.is_empty() {
        return (gpus, others);
    }
    let header = &rows[0];
    let name_col = column(header, "Name");
    let drv_col = column(header, "DriverVersion");
    let pnp_col = column(header, "PNPDeviceID");
    for row in rows.iter().skip(1) {
        let name = name_col.and_then(|i| row.get(i)).cloned().unwrap_or_default();
        let pnp = pnp_col.and_then(|i| row.get(i)).cloned().unwrap_or_default();
        let drv = drv_col.and_then(|i| row.get(i)).cloned();
        let is_amd = pnp.to_uppercase().contains("VEN_1002")
            || name.to_uppercase().contains("AMD")
            || name.to_uppercase().contains("RADEON");
        if !is_amd {
            others += 1;
            continue;
        }
        gpus.push(GpuSample {
            card: name.clone(),
            name: Some(name),
            pci_id: pnp.split('\\').nth(1).map(|s| s.to_string()),
            driver: Some("Windows WDDM (AMD driver)".to_string()),
            driver_version: drv,
            sensors_readable: false,
            ..Default::default()
        });
    }
    (gpus, others)
}

pub fn cpu_from_csv(text: &str) -> CpuSample {
    let rows = parse_csv(text);
    let mut cpu = CpuSample::default();
    if rows.len() < 2 {
        return cpu;
    }
    let header = &rows[0];
    let row = &rows[1];
    let get = |name: &str| column(header, name).and_then(|i| row.get(i)).cloned();
    cpu.model = get("Name");
    cpu.vendor = get("Manufacturer");
    cpu.threads = get("NumberOfLogicalProcessors").and_then(|v| v.trim().parse().ok());
    cpu.max_mhz = get("MaxClockSpeed").and_then(|v| v.trim().parse().ok());
    cpu
}

pub fn os_from_csv(text: &str) -> Option<String> {
    let rows = parse_csv(text);
    if rows.len() < 2 {
        return None;
    }
    let header = &rows[0];
    let row = &rows[1];
    let caption = column(header, "Caption").and_then(|i| row.get(i)).cloned()?;
    let build = column(header, "BuildNumber").and_then(|i| row.get(i)).cloned();
    Some(match build {
        Some(b) => format!("{} (build {})", caption.trim(), b.trim()),
        None => caption.trim().to_string(),
    })
}

#[cfg(windows)]
fn run_ps(script: &str) -> Result<String, String> {
    use std::process::Command;
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|e| format!("could not start powershell: {}", e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() { "powershell exited with an error".to_string() } else { err });
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

#[cfg(windows)]
pub fn collect(_root: &std::path::Path) -> Snapshot {
    let mut snap = Snapshot::empty(Platform::Windows, "C:\\");
    snap.notes.push(
        "Windows: miyar reads device identity and driver version through WMI/CIM. \
         Clocks, power, fan speed and temperatures are not available without AMD's \
         ADLX/ADL SDK, which miyar does not ship, so none are reported here."
            .to_string(),
    );
    match run_ps("Get-CimInstance Win32_VideoController | Select-Object Name,DriverVersion,PNPDeviceID | ConvertTo-Csv -NoTypeInformation") {
        Ok(text) => {
            let (gpus, others) = gpus_from_csv(&text);
            snap.gpus = gpus;
            snap.non_amd_gpus = others;
        }
        Err(e) => snap.notes.push(format!("WMI video query failed: {}", e)),
    }
    match run_ps("Get-CimInstance Win32_Processor | Select-Object Name,Manufacturer,NumberOfLogicalProcessors,MaxClockSpeed | ConvertTo-Csv -NoTypeInformation") {
        Ok(text) => snap.cpu = cpu_from_csv(&text),
        Err(e) => snap.notes.push(format!("WMI processor query failed: {}", e)),
    }
    match run_ps("Get-CimInstance Win32_OperatingSystem | Select-Object Caption,BuildNumber | ConvertTo-Csv -NoTypeInformation") {
        Ok(text) => snap.os = os_from_csv(&text),
        Err(e) => snap.notes.push(format!("WMI OS query failed: {}", e)),
    }
    snap.kernel = None;
    snap
}

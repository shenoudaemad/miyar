//! Data model shared by the Linux and Windows readers.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Linux,
    Windows,
}

#[derive(Clone, Default)]
pub struct GpuSample {
    pub card: String,
    pub pci_id: Option<String>,
    pub name: Option<String>,
    pub driver: Option<String>,
    pub driver_version: Option<String>,
    pub vbios: Option<String>,
    pub temp_edge_c: Option<f64>,
    pub temp_junction_c: Option<f64>,
    pub temp_mem_c: Option<f64>,
    pub temp_crit_c: Option<f64>,
    pub power_avg_w: Option<f64>,
    pub power_cap_w: Option<f64>,
    pub power_cap_max_w: Option<f64>,
    pub fan_rpm: Option<u64>,
    pub sclk_mhz: Option<u64>,
    pub mclk_mhz: Option<u64>,
    pub sclk_max_mhz: Option<u64>,
    pub gfx_busy_pct: Option<f64>,
    pub mem_busy_pct: Option<f64>,
    pub perf_level: Option<String>,
    pub vram_total_bytes: Option<u64>,
    pub pcie_current: Option<String>,
    pub pcie_max: Option<String>,
    /// True when hwmon values were actually readable (root can see them only
    /// with the driver bound; containers and VMs often expose none).
    pub sensors_readable: bool,
}

#[derive(Clone, Default)]
pub struct CpuSample {
    pub vendor: Option<String>,
    pub model: Option<String>,
    pub threads: Option<u32>,
    pub tctl_c: Option<f64>,
    pub tccd_c: Vec<f64>,
    pub scaling_driver: Option<String>,
    pub governor: Option<String>,
    pub cur_mhz: Option<u64>,
    pub min_mhz: Option<u64>,
    pub max_mhz: Option<u64>,
    pub epp: Option<String>,
    pub amd_pstate_status: Option<String>,
    pub thermal_driver_seen: bool,
}

#[derive(Clone)]
pub struct Snapshot {
    pub platform: Platform,
    pub root: String,
    pub kernel: Option<String>,
    pub os: Option<String>,
    pub amdgpu_module_version: Option<String>,
    pub gpus: Vec<GpuSample>,
    pub non_amd_gpus: usize,
    pub cpu: CpuSample,
    /// Anything the reader could not do on this platform, stated plainly.
    pub notes: Vec<String>,
}

impl Snapshot {
    pub fn empty(platform: Platform, root: &str) -> Snapshot {
        Snapshot {
            platform,
            root: root.to_string(),
            kernel: None,
            os: None,
            amdgpu_module_version: None,
            gpus: Vec::new(),
            non_amd_gpus: 0,
            cpu: CpuSample::default(),
            notes: Vec::new(),
        }
    }
}

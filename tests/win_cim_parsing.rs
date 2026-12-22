//! The Windows reader parses WMI/CIM output. These tests run on Linux against
//! captured output shapes, because the build machine has no Windows install.
//! What is proven: the CSV from Get-CimInstance is parsed into the right
//! fields and AMD devices are told apart from other vendors. What is not
//! proven: behaviour on a real Windows machine (README states this).

use miyar::win_cim::{cpu_from_csv, gpus_from_csv, os_from_csv, parse_csv};

const VIDEO_CSV: &str = "\
\"Name\",\"DriverVersion\",\"PNPDeviceID\"
\"AMD Radeon RX 7900 XTX\",\"32.0.21025.10016\",\"PCI\\VEN_1002&DEV_744C&SUBSYS_0E3B1002&REV_C8\\6&1A2B3C4D&0&00000008\"
\"Microsoft Basic Display Adapter\",\"10.0.22621.1\",\"PCI\\VEN_1414&DEV_008C&SUBSYS_00000000&REV_00\\4&2B3C4D5E&0&00E0\"
\"NVIDIA GeForce RTX 3080\",\"31.0.15.3699\",\"PCI\\VEN_10DE&DEV_2206&SUBSYS_146219DA&REV_A1\\4&2283F625&0&0019\"
";

const CPU_CSV: &str = "\
\"Name\",\"Manufacturer\",\"NumberOfLogicalProcessors\",\"MaxClockSpeed\"
\"AMD Ryzen 9 7950X 16-Core Processor\",\"AuthenticAMD\",\"32\",\"4500\"
";

const OS_CSV: &str = "\
\"Caption\",\"BuildNumber\"
\"Microsoft Windows 11 Pro\",\"26100\"
";

#[test]
fn csv_parsing_handles_quotes_and_commas() {
    let rows = parse_csv(VIDEO_CSV);
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0], vec!["Name", "DriverVersion", "PNPDeviceID"]);
    assert_eq!(rows[1][0], "AMD Radeon RX 7900 XTX");
    let tricky = parse_csv("\"a, b\",\"c\"\"d\"\n");
    assert_eq!(tricky[0], vec!["a, b", "c\"d"]);
}

#[test]
fn only_amd_adapters_are_kept() {
    let (gpus, others) = gpus_from_csv(VIDEO_CSV);
    assert_eq!(gpus.len(), 1);
    assert_eq!(others, 2);
    let gpu = &gpus[0];
    assert_eq!(gpu.name.as_deref(), Some("AMD Radeon RX 7900 XTX"));
    assert_eq!(gpu.driver_version.as_deref(), Some("32.0.21025.10016"));
    assert_eq!(gpu.pci_id.as_deref(), Some("VEN_1002&DEV_744C&SUBSYS_0E3B1002&REV_C8"));
    // Windows gives identity, never sensors: the reader must not invent any
    assert!(!gpu.sensors_readable);
    assert!(gpu.temp_edge_c.is_none());
    assert!(gpu.power_avg_w.is_none());
}

#[test]
fn cpu_and_os_rows_are_mapped() {
    let cpu = cpu_from_csv(CPU_CSV);
    assert_eq!(cpu.model.as_deref(), Some("AMD Ryzen 9 7950X 16-Core Processor"));
    assert_eq!(cpu.vendor.as_deref(), Some("AuthenticAMD"));
    assert_eq!(cpu.threads, Some(32));
    assert_eq!(cpu.max_mhz, Some(4500));

    let os = os_from_csv(OS_CSV).unwrap();
    assert!(os.contains("Windows 11 Pro"));
    assert!(os.contains("26100"));
}

#[test]
fn windows_gpu_name_resolves_in_the_compatibility_database() {
    let (gpus, _) = gpus_from_csv(VIDEO_CSV);
    let db = miyar::compat::Db::load();
    let name = miyar::compat::name_from_kernel(gpus[0].name.as_deref().unwrap());
    let hits = db.find(&name, 1);
    assert_eq!(hits[0].product.name, "AMD Radeon RX 7900 XTX");
}

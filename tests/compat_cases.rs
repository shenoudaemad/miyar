//! The compatibility database is checked against the AMD pages it was built
//! from. Each test names the case it pins down, and the same cases are written
//! up in docs/VERIFICATION.md.

use miyar::compat::{Db, Status};
use std::fs;
use std::path::{Path, PathBuf};

fn snapshots() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data").join("snapshots")
}

fn read(name: &str) -> String {
    fs::read_to_string(snapshots().join(name))
        .unwrap_or_else(|e| panic!("cannot read {}: {}", name, e))
}

/// Names listed in a "supported hardware" excerpt.
fn listed(name: &str) -> Vec<String> {
    read(name)
        .lines()
        .filter(|l| l.starts_with("  ") && !l.trim_start().starts_with('#'))
        .map(|l| l.trim().to_string())
        .collect()
}

/// Rows of the system-requirements excerpt: "name | arch | gfx | status".
fn sysreq_rows() -> Vec<(String, String, String, String)> {
    read("rocm-10.2.0-system-requirements.txt")
        .lines()
        .filter(|l| l.contains(" | "))
        .filter_map(|l| {
            let f: Vec<&str> = l.split(" | ").collect();
            if f.len() == 4 {
                Some((f[0].trim().to_string(), f[1].trim().to_string(), f[2].trim().to_string(), f[3].trim().to_string()))
            } else {
                None
            }
        })
        .collect()
}

fn status_of(db: &Db, product: &str, rocm: &str) -> Status {
    db.claims_for(product)
        .into_iter()
        .find(|c| c.rocm == rocm)
        .unwrap_or_else(|| panic!("no claim for {} at ROCm {}", product, rocm))
        .status
}

fn product_named(db: &Db, name: &str) -> String {
    db.products
        .iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("product {} missing from the database", name))
        .name
        .clone()
}

#[test]
fn case_1_rx_7900_xtx_is_supported_in_every_checked_release() {
    let db = Db::load();
    let p = product_named(&db, "AMD Radeon RX 7900 XTX");
    assert_eq!(status_of(&db, &p, "6.3.4"), Status::Supported);
    assert_eq!(status_of(&db, &p, "7.2.1"), Status::Supported);
    assert_eq!(status_of(&db, &p, "10.2.0"), Status::Supported);

    // and AMD's own pages say the same thing
    assert!(listed("rocm-6.3.4-radeon-support.txt").contains(&p));
    assert!(listed("rocm-7.2.1-radeon-support.txt").contains(&p));
    assert!(sysreq_rows().iter().any(|r| r.0 == p && r.3 == "supported"));
}

#[test]
fn case_2_rx_7800_xt_was_added_after_rocm_6_3_4() {
    let db = Db::load();
    let p = product_named(&db, "AMD Radeon RX 7800 XT");
    assert_eq!(status_of(&db, &p, "6.3.4"), Status::Unsupported);
    assert_eq!(status_of(&db, &p, "7.2.1"), Status::Supported);
    assert!(!listed("rocm-6.3.4-radeon-support.txt").contains(&p));
    assert!(listed("rocm-7.2.1-radeon-support.txt").contains(&p));
}

#[test]
fn case_3_radeon_pro_vii_is_marked_unsupported_by_amd() {
    let db = Db::load();
    let p = product_named(&db, "AMD Radeon PRO VII");
    assert_eq!(status_of(&db, &p, "10.2.0"), Status::Unsupported);
    let row = sysreq_rows()
        .into_iter()
        .find(|r| r.0 == p)
        .expect("PRO VII should appear in AMD's table");
    assert_eq!(row.3, "unsupported");
    assert_eq!(row.2, "gfx906");
}

#[test]
fn case_4_rx_9050_is_documented_but_not_supported() {
    // In AMD's GPU specifications page, absent from the supported table.
    let db = Db::load();
    let p = product_named(&db, "AMD Radeon RX 9050");
    assert_eq!(status_of(&db, &p, "10.2.0"), Status::Unsupported);
    assert!(!sysreq_rows().iter().any(|r| r.0 == p));
}

#[test]
fn case_5_ryzen_ai_max_plus_395_is_a_supported_rocm_apu() {
    let db = Db::load();
    let p = product_named(&db, "AMD Ryzen AI Max+ 395");
    assert_eq!(status_of(&db, &p, "7.2.1"), Status::Supported);
    assert!(listed("rocm-7.2.1-ryzen-support.txt").contains(&p));
    let prod = db.products.iter().find(|x| x.name == p).unwrap();
    assert_eq!(prod.gfx, "gfx1151");
}

#[test]
fn case_6_desktop_ryzen_is_not_a_rocm_target() {
    let db = Db::load();
    let hits = db.find("ryzen 9 9950X", 1);
    assert!(!hits.is_empty(), "9950X should resolve");
    let p = hits[0].product;
    assert_eq!(p.name, "AMD Ryzen 9000 series (Zen 5, desktop)");
    let claim = db.claims_for(&p.name).into_iter().next().unwrap();
    assert_eq!(claim.status, Status::NotATarget);
    assert!(p.platform.contains("AM5"));
}

/// The invariant behind the whole database: a "supported" row must be a name
/// AMD lists for that release, and an "unsupported" row must not be listed.
#[test]
fn every_claim_agrees_with_the_captured_page() {
    let db = Db::load();
    let radeon634 = listed("rocm-6.3.4-radeon-support.txt");
    let radeon721 = listed("rocm-7.2.1-radeon-support.txt");
    let ryzen721 = listed("rocm-7.2.1-ryzen-support.txt");
    let sysreq = sysreq_rows();
    let mut checked = 0usize;
    for claim in &db.claims {
        if claim.status == Status::NotATarget {
            continue;
        }
        // The support table carries an explicit status column, so compare
        // against it directly; the Radeon/Ryzen matrices list only what works.
        if claim.source.contains("system-requirements") {
            match sysreq.iter().find(|r| r.0 == claim.product) {
                Some(row) => assert_eq!(
                    row.3,
                    claim.status.as_str(),
                    "{} disagrees with AMD's table at ROCm {}",
                    claim.product,
                    claim.rocm
                ),
                None => assert_eq!(
                    claim.status,
                    Status::Unsupported,
                    "{} is missing from AMD's table but the database does not say unsupported",
                    claim.product
                ),
            }
            checked += 1;
            continue;
        }
        let present = if claim.source.contains("docs-6.3.4") {
            radeon634.contains(&claim.product)
        } else if claim.source.contains("compatibilityrad") {
            radeon721.contains(&claim.product)
        } else if claim.source.contains("compatibilityryz") {
            ryzen721.contains(&claim.product)
        } else {
            panic!("claim from an unknown source: {}", claim.source)
        };
        match claim.status {
            Status::Supported | Status::Partial => assert!(
                present,
                "{} claims support at ROCm {} but AMD's page does not list it",
                claim.product, claim.rocm
            ),
            Status::Unsupported => assert!(
                !present,
                "{} is listed on AMD's page for ROCm {} but the database says unsupported",
                claim.product, claim.rocm
            ),
            Status::NotATarget => {}
        }
        checked += 1;
    }
    assert!(checked > 100, "expected a substantial database, checked {}", checked);
}

#[test]
fn queries_resolve_to_the_right_product() {
    let db = Db::load();
    let cases = [
        ("rx 7900 xtx", "AMD Radeon RX 7900 XTX"),
        ("7900xtx", "AMD Radeon RX 7900 XTX"),
        ("RX 9070 XT", "AMD Radeon RX 9070 XT"),
        ("radeon pro w7900", "AMD Radeon PRO W7900"),
        ("mi300x", "AMD Instinct MI300X"),
        ("ai max+ 395", "AMD Ryzen AI Max+ 395"),
        ("ryzen ai 9 hx 370", "AMD Ryzen AI 9 HX 370"),
        ("ryzen 7 7800x3d", "AMD Ryzen 7000 series (Zen 4, desktop)"),
        ("EPYC 9655", "AMD EPYC 9005 series (Zen 5, SP5)"),
        ("AMD Ryzen 9 9950X 16-Core Processor", "AMD Ryzen 9000 series (Zen 5, desktop)"),
    ];
    for (query, expected) in cases {
        let hits = db.find(query, 1);
        assert!(!hits.is_empty(), "no match for {}", query);
        assert_eq!(hits[0].product.name, expected, "wrong match for {}", query);
    }
}

#[test]
fn a_non_amd_part_does_not_match_anything() {
    let db = Db::load();
    assert!(db.find("geforce rtx 4090", 3).is_empty());
    assert!(db.find("intel core i9-13900k", 3).is_empty());
}

#[test]
fn kernel_reported_gpu_names_map_onto_database_entries() {
    let db = Db::load();
    for raw in [
        "Navi 31 [Radeon RX 7900 XTX]",
        "AMD Radeon RX 7800 XT (0x747e)",
        "Navi 32 [Radeon RX 7800 XT]",
    ] {
        let clean = miyar::compat::name_from_kernel(raw);
        let hits = db.find(&clean, 1);
        assert!(!hits.is_empty(), "{} -> {} found no product", raw, clean);
    }
}

//! Command line surface.

use crate::compat::{self, Db, Kind, Status};
use crate::json::{obj, J};
use crate::model::Snapshot;
use crate::report;
use crate::style::Style;
use std::path::PathBuf;

const HELP: &str = "\
miyar - open AMD control panel (Radeon + Ryzen), Linux and Windows

USAGE
  miyar <command> [options]

COMMANDS
  compat <model>     Is this Radeon card / Ryzen part supported by ROCm,
                     and which amdgpu driver and kernel does it need?
                     Try: rx 7900 xtx, rx 7800 xt, 9070 xt, 9950x, ai max+ 395
  sensors            Live clocks, temperatures, power and fan from sysfs/hwmon
  report             Machine report: hardware, support verdict, what is limited
  matrix             The whole compatibility matrix as a table
  sources            Where the compatibility data came from
  fixtures           Write sample sysfs trees (for trying sensors without AMD hardware)
  help               This text

OPTIONS
  --json             Machine readable output
  --all              compat: show every match, not just the best one
  --root <path>      Read sysfs from another root (used by the test fixtures)
  --samples <n>      sensors: take n samples
  --interval-ms <n>  sensors: delay between samples (default 1000)
  --color[=auto|always|never]   ANSI colour control
  -v, --version      Version
";

struct Args {
    json: bool,
    all: bool,
    root: PathBuf,
    samples: u32,
    interval_ms: u64,
    color: Option<bool>,
    positional: Vec<String>,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args {
        json: false,
        all: false,
        root: PathBuf::from("/"),
        samples: 1,
        interval_ms: 1000,
        color: None,
        positional: Vec::new(),
    };
    let mut i = 0;
    while i < argv.len() {
        let a = argv[i].as_str();
        match a {
            "--json" => args.json = true,
            "--all" => args.all = true,
            "--color" => args.color = Some(true),
            "--no-color" => args.color = Some(false),
            "-v" | "--version" => args.positional.push("version".to_string()),
            "--root" => {
                i += 1;
                args.root = PathBuf::from(argv.get(i).ok_or("--root needs a path")?);
            }
            "--samples" => {
                i += 1;
                args.samples = argv
                    .get(i)
                    .ok_or("--samples needs a number")?
                    .parse()
                    .map_err(|_| "--samples needs a number")?;
            }
            "--interval-ms" => {
                i += 1;
                args.interval_ms = argv
                    .get(i)
                    .ok_or("--interval-ms needs a number")?
                    .parse()
                    .map_err(|_| "--interval-ms needs a number")?;
            }
            other if other.starts_with("--color=") => {
                args.color = Some(match &other["--color=".len()..] {
                    "always" => true,
                    "never" => false,
                    _ => return Ok(args),
                });
            }
            other if other.starts_with('-') && other != "-" => {
                return Err(format!("unknown option {}", other));
            }
            other => args.positional.push(other.to_string()),
        }
        i += 1;
    }
    Ok(args)
}

fn collect(root: &PathBuf) -> Snapshot {
    #[cfg(windows)]
    {
        let _ = root;
        crate::win_cim::collect(std::path::Path::new("C:\\"))
    }
    #[cfg(not(windows))]
    {
        crate::linux_sysfs::collect(root)
    }
}

pub fn run(argv: &[String]) -> i32 {
    let args = match parse_args(argv) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("miyar: {}", e);
            eprintln!("try: miyar help");
            return 2;
        }
    };
    let st = Style::auto(args.color);
    let cmd = args.positional.first().map(|s| s.as_str()).unwrap_or("help");
    match cmd {
        "help" | "-h" | "--help" => {
            print!("{}", HELP);
            0
        }
        "version" => {
            println!("miyar {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "compat" => cmd_compat(&args, &st),
        "sensors" => cmd_sensors(&args, &st),
        "report" => cmd_report(&args, &st),
        "matrix" => cmd_matrix(&args, &st),
        "sources" => cmd_sources(&args, &st),
        "fixtures" => cmd_fixtures(&args, &st),
        other => {
            eprintln!("miyar: unknown command '{}'", other);
            eprintln!("try: miyar help");
            2
        }
    }
}

fn cmd_compat(args: &Args, st: &Style) -> i32 {
    let query = args.positional[1..].join(" ");
    if query.trim().is_empty() {
        eprintln!("miyar: compat needs a model, e.g. miyar compat \"rx 7900 xtx\"");
        return 2;
    }
    let db = Db::load();
    let hits = db.find(&query, if args.all { 50 } else { 1 });
    if args.json {
        let items: Vec<J> = hits.iter().map(|h| compat::hit_json(h, &db)).collect();
        let out = obj(vec![
            ("query", J::str(&query)),
            ("match_count", J::Int(hits.len() as i64)),
            ("database", obj(vec![
                ("products", J::Int(db.products.len() as i64)),
                ("claims", J::Int(db.claims.len() as i64)),
            ])),
            ("matches", J::Arr(items)),
        ]);
        println!("{}", out.render());
        return 0;
    }
    if hits.is_empty() {
        println!();
        println!(
            "  {} no product in the database matches \"{}\"",
            st.warn("no match:"),
            query
        );
        println!(
            "  {}",
            st.dim("AMD: a GPU that is not listed in its ROCm support tables is not officially supported.")
        );
        let loose = db.find(&query, 5);
        if !loose.is_empty() {
            println!("  {}", st.dim("closest entries:"));
            for h in loose {
                println!("    {}", h.product.name);
            }
        }
        println!();
        return 1;
    }
    for hit in &hits {
        compat::render_hit(hit, &db, st);
    }
    if hits.len() == 1 && !args.all {
        let more = db.find(&query, 6);
        let others: Vec<&compat::Hit> = more.iter().skip(1).collect();
        if !others.is_empty() {
            println!();
            print!("  {}", st.dim("also matched: "));
            let names: Vec<String> = others.iter().map(|h| h.product.name.clone()).collect();
            println!("{}", st.dim(&names.join(", ")));
            println!("  {}", st.dim("(miyar compat --all <model> shows every match)"));
        }
    }
    println!();
    println!(
        "  {}",
        st.dim(&format!(
            "database: {} products, {} claims · miyar compat --all · miyar sources",
            db.products.len(),
            db.claims.len()
        ))
    );
    println!();
    0
}

fn cmd_sensors(args: &Args, st: &Style) -> i32 {
    let mut samples = args.samples.max(1);
    let mut first = true;
    while samples > 0 {
        let snap = collect(&args.root);
        if args.json {
            let gpus: Vec<J> = snap
                .gpus
                .iter()
                .map(|g| {
                    obj(vec![
                        ("card", J::str(&g.card)),
                        ("name", J::opt_str(&g.name)),
                        ("temp_edge_c", J::opt_num(g.temp_edge_c)),
                        ("temp_junction_c", J::opt_num(g.temp_junction_c)),
                        ("temp_mem_c", J::opt_num(g.temp_mem_c)),
                        ("temp_crit_c", J::opt_num(g.temp_crit_c)),
                        ("power_avg_w", J::opt_num(g.power_avg_w)),
                        ("power_cap_w", J::opt_num(g.power_cap_w)),
                        ("power_cap_max_w", J::opt_num(g.power_cap_max_w)),
                        ("fan_rpm", J::opt_int(g.fan_rpm)),
                        ("sclk_mhz", J::opt_int(g.sclk_mhz)),
                        ("sclk_max_mhz", J::opt_int(g.sclk_max_mhz)),
                        ("mclk_mhz", J::opt_int(g.mclk_mhz)),
                        ("gfx_busy_pct", J::opt_num(g.gfx_busy_pct)),
                        ("mem_busy_pct", J::opt_num(g.mem_busy_pct)),
                        ("perf_level", J::opt_str(&g.perf_level)),
                        ("sensors_readable", J::Bool(g.sensors_readable)),
                    ])
                })
                .collect();
            let out = obj(vec![
                ("platform", J::str(if cfg!(windows) { "windows" } else { "linux" })),
                ("root", J::str(&snap.root)),
                ("gpus", J::Arr(gpus)),
                ("non_amd_gpus", J::Int(snap.non_amd_gpus as i64)),
                (
                    "cpu",
                    obj(vec![
                        ("model", J::opt_str(&snap.cpu.model)),
                        ("tctl_c", J::opt_num(snap.cpu.tctl_c)),
                        (
                            "tccd_c",
                            J::Arr(snap.cpu.tccd_c.iter().map(|v| J::Num(*v)).collect()),
                        ),
                        ("cur_mhz", J::opt_int(snap.cpu.cur_mhz)),
                        ("max_mhz", J::opt_int(snap.cpu.max_mhz)),
                        ("scaling_driver", J::opt_str(&snap.cpu.scaling_driver)),
                    ]),
                ),
                ("notes", J::Arr(snap.notes.iter().map(|n| J::str(n)).collect())),
            ]);
            println!("{}", out.render());
            return 0;
        }

        if first {
            let mut head = String::from("miyar sensors");
            if let Some(os) = &snap.os {
                head.push_str(" · ");
                head.push_str(os);
            }
            if let Some(k) = &snap.kernel {
                head.push_str(&format!(" · kernel {}", k));
            }
            println!("{}", st.title(&head));
            println!();
        }
        if snap.gpus.is_empty() {
            println!("  {}", st.warn("no AMD GPU on this machine"));
            if snap.non_amd_gpus > 0 {
                println!(
                    "  {}",
                    st.dim(&format!(
                        "{} non-AMD display controller(s) present; amdgpu sensors do not apply",
                        snap.non_amd_gpus
                    ))
                );
            } else {
                println!("  {}", st.dim("nothing to sample - exiting cleanly"));
            }
        }
        for g in &snap.gpus {
            let name = g.name.clone().unwrap_or_else(|| "Radeon".to_string());
            println!("  {}  {}", st.bold(&name), st.dim(&g.card));
            let t = |v: Option<f64>| v.map(|x| format!("{:.0} °C", x)).unwrap_or_else(|| "-".into());
            println!(
                "    {:<10} {:>8} edge · {:>8} junction · {:>8} mem",
                "temp",
                t(g.temp_edge_c),
                t(g.temp_junction_c),
                t(g.temp_mem_c)
            );
            let now = g.power_avg_w.map(|v| format!("{:.0} W", v)).unwrap_or_else(|| "-".into());
            let cap = g.power_cap_w.map(|v| format!("{:.0} W", v)).unwrap_or_else(|| "-".into());
            let max = g.power_cap_max_w.map(|v| format!("{:.0} W", v)).unwrap_or_else(|| "-".into());
            println!(
                "    {:<10} {:>8} now · {:>8} cap · {:>8} max",
                "power", now, cap, max
            );
            println!(
                "    {:<10} {:>8} sclk · {:>8} mclk · {:>8} fan",
                "clocks",
                g.sclk_mhz.map(|v| format!("{} MHz", v)).unwrap_or_else(|| "-".into()),
                g.mclk_mhz.map(|v| format!("{} MHz", v)).unwrap_or_else(|| "-".into()),
                g.fan_rpm.map(|v| format!("{} rpm", v)).unwrap_or_else(|| "-".into()),
            );
            println!(
                "    {:<10} {:>8} busy · {:>8} mem · perf level {}",
                "load",
                g.gfx_busy_pct.map(|v| format!("{:.0} %", v)).unwrap_or_else(|| "-".into()),
                g.mem_busy_pct.map(|v| format!("{:.0} %", v)).unwrap_or_else(|| "-".into()),
                g.perf_level.clone().unwrap_or_else(|| "-".into()),
            );
        }
        println!();
        println!(
            "  {:<10} {} · {} · {} MHz of {} MHz",
            st.dim("cpu"),
            snap.cpu.model.clone().unwrap_or_else(|| "n/a".into()),
            snap.cpu.tctl_c.map(|v| format!("Tctl {:.0} °C", v)).unwrap_or_else(|| "no k10temp".into()),
            snap.cpu.cur_mhz.unwrap_or(0),
            snap.cpu.max_mhz.unwrap_or(0),
        );
        for note in &snap.notes {
            println!("  {}", st.dim(&format!("note: {}", note)));
        }
        println!();
        samples -= 1;
        first = false;
        if samples > 0 {
            std::thread::sleep(std::time::Duration::from_millis(args.interval_ms));
        }
    }
    0
}

fn cmd_report(args: &Args, st: &Style) -> i32 {
    let snap = collect(&args.root);
    let db = Db::load();
    let rep = report::build(snap, &db);
    if args.json {
        println!("{}", report::to_json(&rep).render());
    } else {
        report::print_text(&rep, st);
    }
    0
}

fn cmd_matrix(args: &Args, st: &Style) -> i32 {
    let db = Db::load();
    let mut versions: Vec<String> = Vec::new();
    for c in &db.claims {
        if c.rocm != "all" && !versions.contains(&c.rocm) {
            versions.push(c.rocm.clone());
        }
    }
    versions.sort_by_key(|v| compat::version_key(v));

    let rows: Vec<&compat::Product> = db
        .products
        .iter()
        .filter(|p| args.all || p.kind == Kind::Gpu)
        .collect();

    if args.json {
        let items: Vec<J> = rows
            .iter()
            .map(|p| {
                let cells: Vec<J> = versions
                    .iter()
                    .map(|v| {
                        let status = db
                            .claims_for(&p.name)
                            .into_iter()
                            .find(|c| &c.rocm == v)
                            .map(|c| c.status.as_str())
                            .unwrap_or("unlisted");
                        J::str(status)
                    })
                    .collect();
                obj(vec![
                    ("name", J::str(&p.name)),
                    ("kind", J::str(p.kind.as_str())),
                    ("arch", J::str(&p.arch)),
                    ("gfx", J::str(&p.gfx)),
                    ("rocm", J::Arr(versions.iter().map(|v| J::str(v)).collect())),
                    ("support", J::Arr(cells)),
                ])
            })
            .collect();
        println!("{}", obj(vec![("products", J::Arr(items))]).render());
        return 0;
    }

    let width = rows.iter().map(|p| p.name.len()).max().unwrap_or(10);
    print!("{:<width$}", "product", width = width);
    for v in &versions {
        print!("  {:>7}", v);
    }
    println!();
    for p in rows {
        print!("{:<width$}", p.name, width = width);
        for v in &versions {
            let status = db
                .claims_for(&p.name)
                .into_iter()
                .find(|c| &c.rocm == v)
                .map(|c| c.status);
            let cell = match status {
                Some(Status::Supported) => st.ok("      +"),
                Some(Status::Unsupported) => st.bad("      -"),
                Some(Status::Partial) => st.warn("      ~"),
                Some(Status::NotATarget) => st.dim("      ."),
                None => st.dim("      ?"),
            };
            print!("  {}", cell);
        }
        println!();
    }
    println!();
    println!(
        "  {}",
        st.dim("+ supported   - not supported   ~ partial   . not a ROCm target   ? unlisted")
    );
    println!(
        "  {}",
        st.dim(&format!(
            "{} products · {} claims · source URLs: miyar sources",
            db.products.len(),
            db.claims.len()
        ))
    );
    0
}

fn cmd_fixtures(args: &Args, st: &Style) -> i32 {
    let dir = if args.root == std::path::Path::new("/") {
        std::path::PathBuf::from("miyar-fixtures")
    } else {
        args.root.clone()
    };
    match crate::fixtures::write_all(&dir) {
        Ok(written) => {
            println!("{}", st.title("miyar fixtures"));
            println!();
            for path in written {
                println!("  {}", path);
            }
            println!();
            println!(
                "  {}",
                st.dim("point --root at one of these to try the sensor path: miyar report --root <dir>")
            );
            println!();
            0
        }
        Err(e) => {
            eprintln!("miyar: could not write fixtures to {}: {}", dir.display(), e);
            1
        }
    }
}

fn cmd_sources(args: &Args, st: &Style) -> i32 {
    let db = Db::load();
    let src = db.sources();
    if args.json {
        let items: Vec<J> = src
            .iter()
            .map(|(u, n)| obj(vec![("url", J::str(u)), ("claims", J::Int(*n as i64))]))
            .collect();
        println!("{}", obj(vec![("sources", J::Arr(items))]).render());
        return 0;
    }
    println!("{}", st.title("miyar compatibility sources"));
    println!();
    for (url, n) in &src {
        println!("  {:<3} {}", n, url);
    }
    println!();
    println!(
        "  {}",
        st.dim("captured 2026-12-22; raw pages kept in data/snapshots/, database rebuilt by tools/build_compat_db.py")
    );
    println!();
    0
}

//! Binary entry point. All the work lives in the library crate so the test
//! suite can exercise the same code paths.

fn main() {
    // Piping into `head` closes stdout early; that is not worth a panic
    // message and a backtrace.
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.to_string().contains("Broken pipe") {
            std::process::exit(0);
        }
        default(info);
    }));
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = miyar::cli::run(&argv);
    std::process::exit(code);
}

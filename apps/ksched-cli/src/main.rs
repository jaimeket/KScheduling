//! `ksched-cli`: see `ksched-cli --help`.

fn main() {
    match ksched_cli::run(std::env::args()) {
        Ok(output) => {
            if !output.is_empty() {
                println!("{output}");
            }
        }
        Err(e) => {
            eprintln!("error: {e:#}");
            std::process::exit(1);
        }
    }
}

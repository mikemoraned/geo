use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use doclinks::broken_links;

/// Checks that every relative link between the markdown files under each root resolves.
#[derive(Parser)]
#[command(about, long_about = None)]
struct Args {
    /// A directory whose markdown files to check. Repeat for each.
    #[arg(value_name = "ROOT", required = true)]
    roots: Vec<PathBuf>,
}

fn main() -> ExitCode {
    let args = Args::parse();

    match broken_links(&args.roots) {
        Ok(broken) if broken.is_empty() => ExitCode::SUCCESS,
        Ok(broken) => {
            eprintln!("{} broken link(s):", broken.len());
            for link in broken {
                eprintln!("  {link}");
            }
            ExitCode::FAILURE
        }
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

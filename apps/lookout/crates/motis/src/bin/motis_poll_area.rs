use clap::Parser;
use tracing_subscriber::EnvFilter;

use motis::area::{AreaArgs, fixed_area};
use motis::polling::{PollArgs, Poller};

#[derive(Parser)]
#[command(about = "Poll Motis for every train in one country or region, and log them")]
struct Args {
    #[command(flatten)]
    poll: PollArgs,
    #[command(flatten)]
    area: AreaArgs,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "motis_poll_area=info,motis=info".into()),
        )
        .init();

    let args = Args::parse();
    let root = args.poll.sample.medallion.root()?;

    rustls::crypto::ring::default_provider()
        .install_default()
        .map_err(|_| "a rustls crypto provider was already installed")?;

    let (area, mut coverage) = fixed_area(&root, &args.area).await?;
    Poller::start(&args.poll, &root, Some(area))
        .await?
        .run(&mut coverage)
        .await;
    Ok(())
}

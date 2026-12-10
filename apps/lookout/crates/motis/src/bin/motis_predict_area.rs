use clap::Parser;
use tracing_subscriber::EnvFilter;

use motis::area::{AreaArgs, fixed_area};
use motis::prediction::{PredictArgs, Predictor};

#[derive(Parser)]
#[command(
    about = "Predict every train in one country or region from a Motis server's timetable, over a span of time, and log them"
)]
struct Args {
    #[command(flatten)]
    predict: PredictArgs,
    #[command(flatten)]
    area: AreaArgs,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "motis_predict_area=info,motis=info".into()),
        )
        .init();

    let args = Args::parse();
    let root = args.predict.sample.medallion.root()?;

    rustls::crypto::ring::default_provider()
        .install_default()
        .map_err(|_| "a rustls crypto provider was already installed")?;

    let (area, coverage) = fixed_area(&root, &args.area).await?;
    Predictor::start(&args.predict, &root, area)
        .await?
        .run(&coverage)
        .await;
    Ok(())
}

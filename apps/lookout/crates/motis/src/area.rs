use countries::{CountryAreas, CountryError};
use medallion::{Country, Root};
use medallion_model::Area;
use transport::regions::{RegionCode, RegionError, region_area};

use crate::capture::Coverage;

#[derive(Debug, clap::Args)]
pub struct AreaArgs {
    /// The country to capture, as an ISO 3166-1 alpha-2 code, such as DE. Its shape comes from
    /// the country's newest Overture extract.
    #[arg(long)]
    pub country: Country,
    /// Narrow the country to one of its principal subdivisions, named by its ISO 3166-2 code,
    /// such as DE-TH.
    #[arg(long)]
    pub region: Option<RegionCode>,
}

#[derive(Debug, thiserror::Error)]
pub enum FixedAreaError {
    #[error("reading each country's newest Overture extract: {0}")]
    Areas(#[from] CountryError),
    #[error("the store holds no Overture extract of {}", .0.code())]
    NoExtract(Country),
    #[error("the newest Overture extract holds no shape for {}", .0.code())]
    NoOutline(Country),
    #[error("finding the region: {0}")]
    Region(#[from] RegionError),
    #[error("the newest Overture extract holds no shape for the area to capture")]
    NoShape,
}

pub async fn fixed_area(root: &Root, args: &AreaArgs) -> Result<(Area, Coverage), FixedAreaError> {
    let country = args.country;
    let areas = CountryAreas::newest_per_country(root).await?;
    let extract = areas
        .newest_extract(country)
        .ok_or(FixedAreaError::NoExtract(country))?;
    let release = extract.release;
    let outline = areas
        .outline(country)
        .ok_or(FixedAreaError::NoOutline(country))?
        .clone();
    let (region, area_shapes) = match &args.region {
        Some(code) => {
            let found = region_area(root, &extract.id, country, code).await?;
            (Some(found.region), found.shapes)
        }
        None => (None, areas.shapes_of(country)),
    };
    let coverage = Coverage::area(area_shapes, outline).ok_or(FixedAreaError::NoShape)?;
    tracing::info!(
        country = country.code(),
        region = region.as_ref().map(|region| region.name.as_str()),
        %release,
        "capturing a fixed area"
    );
    Ok((
        Area {
            country,
            overture_region: region,
            overture_release: release,
        },
        coverage,
    ))
}

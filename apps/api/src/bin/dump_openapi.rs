#![forbid(unsafe_code)]

use utoipa::OpenApi;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let json = junto_api::routes::ApiDoc::openapi().to_pretty_json()?;
    println!("{json}");
    Ok(())
}

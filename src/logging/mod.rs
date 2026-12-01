use vetis::VetisResult;
use vetis_tokio::ServerConfig;

pub mod layer;

pub(crate) fn init(_config: &ServerConfig) -> VetisResult<()> {
    Ok(())
}

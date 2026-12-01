use crate::logging;
use crate::{StartCommand, config::parse_file, run_in_background, run_in_foreground};
use serde::Deserialize;
use std::error::Error;
use std::{fs::read_to_string, path::Path, time::Duration};
use tracing::{error, info};
use vetis::VetisServer;
use vetis_tokio::{ServerConfig, Vetis};

#[derive(Deserialize)]
pub struct VetisConfig {
    pub(crate) worker_threads: usize,
    pub(crate) max_blocking_threads: usize,
    pub(crate) server: ServerConfig,
}

async fn run(server_config: ServerConfig, deamon: bool) -> Result<(), Box<dyn Error>> {
    let mut server = Vetis::from_config(server_config);
    if let Err(e) = server.start().await {
        error!("Failed to start server: {}", e);
    }

    if deamon {
        run_in_background().await?;
    } else {
        run_in_foreground().await?
    }

    info!("\nStopping server...");

    server
        .stop()
        .await?;

    // Give 1 ms for cleanup
    tokio::time::sleep(Duration::from_millis(1)).await;

    info!("Server stopped successfully!");

    Ok(())
}

pub(crate) fn start(cmd: StartCommand) -> Result<(), Box<dyn Error>> {
    if let Some(config) = cmd.config {
        if Path::exists(Path::new(&config)) {
            let file = read_to_string(&config);
            if let Ok(file) = file {
                let config = parse_file(&file);
                if let Ok(config) = config {
                    logging::init(&config.server)?;
                    #[cfg(feature = "metrics")]
                    metrics::init();

                    let rt = tokio::runtime::Builder::new_multi_thread()
                        .enable_all()
                        .worker_threads(config.worker_threads)
                        .max_blocking_threads(config.max_blocking_threads)
                        .build()?;
                    rt.block_on(async { run(config.server, cmd.deamon).await })?;
                } else {
                    error!(
                        "Failed to start server: {}",
                        config
                            .err()
                            .unwrap()
                    );
                }
            } else {
                error!("Failed to start server: {}", config);
            }
        } else {
            error!("Failed to start server: Config file does not exist: {}", config);
        }
    } else {
        error!("Failed to start server: No config file specified");
    }

    Ok(())
}

pub(crate) fn stop() -> Result<(), Box<dyn Error>> {
    Ok(())
}

use crate::{
    ConfigArgs, InitArgs, RunArgs, ValidateArgs, config::parse_file, run_in_background,
    run_in_foreground,
};
use ::tracing::{error, info};
use serde::Deserialize;
use std::{error::Error, fs::read_to_string, path::Path, time::Duration};
use vetis::VetisServer;
use vetis_log::providers::tracing;
use vetis_tokio::{ServerConfig, Vetis};

#[derive(Deserialize)]
pub struct VetisConfig {
    pub(crate) worker_threads: usize,
    pub(crate) max_blocking_threads: usize,
    pub(crate) server: ServerConfig,
}

async fn start(server_config: ServerConfig, deamon: bool) -> Result<(), Box<dyn Error>> {
    let mut server = Vetis::from_config(server_config);
    if let Err(e) = server.start().await {
        error!(target: "server", "Failed to start server: {}", e);
    }

    if deamon {
        run_in_background().await?;
    } else {
        run_in_foreground().await?
    }

    info!(target: "server", "Stopping server...");

    server.stop().await?;

    // Give 1 ms for cleanup
    tokio::time::sleep(Duration::from_millis(1)).await;

    info!(target: "server", "Server stopped successfully!");

    Ok(())
}

pub(crate) fn run(cmd: RunArgs) -> Result<(), Box<dyn Error>> {
    if let Some(config) = cmd.config {
        if Path::exists(Path::new(&config)) {
            let file = read_to_string(&config);
            if let Ok(file) = file {
                let config = parse_file(&file);
                if let Ok(config) = config {
                    tracing::init(&config.server)?;
                    #[cfg(feature = "metrics")]
                    metrics::init();

                    let rt = tokio::runtime::Builder::new_multi_thread()
                        .enable_all()
                        .worker_threads(config.worker_threads)
                        .max_blocking_threads(config.max_blocking_threads)
                        .build()?;
                    rt.block_on(async { start(config.server, cmd.deamon).await })?;
                } else {
                    error!(
                        target: "server",
                        "Failed to start server: {}",
                        config
                            .err()
                            .unwrap()
                    );
                }
            } else {
                error!(target: "server", "Failed to start server: {}", config);
            }
        } else {
            error!(target: "server", "Failed to start server: Config file does not exist: {}", config);
        }
    } else {
        error!(target: "server", "Failed to start server: No config file specified");
    }

    Ok(())
}

pub(crate) fn init(_cmd: InitArgs) -> Result<(), Box<dyn Error>> {
    Ok(())
}

pub(crate) fn config(_cmd: ConfigArgs) -> Result<(), Box<dyn Error>> {
    Ok(())
}

pub(crate) fn validate(cmd: ValidateArgs) -> Result<(), Box<dyn Error>> {
    if let Some(config) = cmd.config {
        if Path::exists(Path::new(&config)) {
            let file = read_to_string(&config);
            if let Ok(_file) = file {

                // TODO: Validate file here
            } else {
                println!("Failed to validate configuration: {}", config);
            }
        } else {
            println!(
                "Failed to validate configuration: Config file does not exist: {}",
                config
            );
        }
    } else {
        println!("Failed to validate configuration: No config file specified");
    }

    Ok(())
}

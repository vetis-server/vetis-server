use crate::{FrontArgs, run_in_foreground};
use std::{error::Error, net::Ipv4Addr, time::Duration};
use tracing::{error, info};
use tracing_subscriber::{
    EnvFilter,
    fmt::{self},
    layer::SubscriberExt,
    util::SubscriberInitExt,
};
use vetis::{VetisServer as _, host::HostConfig};
use vetis_static::StaticHookConfig;
use vetis_tokio::Vetis;

async fn init_server(root: &str, port: u16, quiet: bool) -> Result<Vetis, Box<dyn Error>> {
    let stdout_layer = fmt::layer().compact();

    if !quiet {
        tracing_subscriber::registry()
            .with(EnvFilter::new("INFO"))
            .with(stdout_layer)
            .init();
    }

    let host_config = HostConfig::builder()
        .hostname("localhost")
        .root_directory(root)
        .add_bind_address(Ipv4Addr::UNSPECIFIED, port)
        .add_hook(
            StaticHookConfig::builder()
                .directory(root)
                .extensions("\\.(html|js|css|svg|png|ico|jsx|ts|tsx|json|mjs)$")
                .index_files(vec!["index.html".into()])
                .build()?,
        )
        .build()?;

    let server = Vetis::builder()
        .add_host(host_config)
        .build();
    Ok(server)
}

async fn start(cmd: FrontArgs) -> Result<(), Box<dyn Error>> {
    let mut server = init_server(
        &cmd.root,
        cmd.port,
        cmd.quiet
            .unwrap_or(false),
    )
    .await?;

    info!(target: "server", "Starting server...");

    if let Err(e) = server.start().await {
        error!(target: "server", "Failed to start server: {}", e);
    }

    run_in_foreground().await?;

    info!(target: "server", "Stopping server...");

    server
        .stop()
        .await?;

    // Give 1 ms for cleanup
    tokio::time::sleep(Duration::from_millis(1)).await;

    info!(target: "server", "Server stopped successfully!");

    Ok(())
}

pub fn run(cmd: FrontArgs) -> Result<(), Box<dyn Error>> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    rt.block_on(async { start(cmd).await })?;

    Ok(())
}

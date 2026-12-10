use clap::{Args, Parser, Subcommand};
#[cfg(feature = "mimalloc")]
use mimalloc::MiMalloc;
use std::error::Error;
#[cfg(target_family = "unix")]
use tokio::signal::unix::{SignalKind, signal};
#[cfg(target_family = "windows")]
use tokio::signal::windows::{ctrl_c, ctrl_shutdown};
#[cfg(feature = "auth")]
#[allow(unused_imports)]
use vetis_auth::basic::BasicAuthHookConfig;
#[cfg(feature = "cache")]
#[allow(unused_imports)]
use vetis_cache::provider::FilesytemCacheBackendConfig;
#[cfg(feature = "cache")]
#[allow(unused_imports)]
use vetis_cache::provider::MokaCacheBackendConfig;
#[cfg(feature = "dns")]
#[allow(unused_imports)]
use vetis_dns::HookConfig as DnsHookConfig;
#[cfg(feature = "encode")]
#[allow(unused_imports)]
use vetis_encode::EncodeHookConfig;
#[cfg(feature = "flash")]
#[allow(unused_imports)]
use vetis_flash::FlashHookConfig;
#[allow(unused_imports)]
use vetis_log::appender::StderrLogConfig;
#[cfg(feature = "proxy")]
#[allow(unused_imports)]
use vetis_proxy::ProxyHookConfig;
#[cfg(feature = "redir")]
#[allow(unused_imports)]
use vetis_redir::RedirHookConfig;
#[cfg(feature = "rev-proxy")]
#[allow(unused_imports)]
use vetis_rev_proxy::ReverseProxyHookConfig;
#[cfg(feature = "rewrite")]
#[allow(unused_imports)]
use vetis_rewrite::query::QueryRewriteHookConfig;
#[cfg(feature = "static")]
#[allow(unused_imports)]
use vetis_static::StaticHookConfig;

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

mod config;
mod feat;
#[cfg(feature = "metrics")]
mod metrics;

#[derive(Parser)]
#[command(
    name = "vetis",
    version,
    about = "VeTiS - A Very Tiny Server",
    long_about = r#"
Vetis - A Very Tiny Server

Usage:
    vetis [COMMAND] [OPTIONS]

Commands:
    run
    init
    validate
    config

Options:
    -h, --help       Print help information
    -V, --version    Print version information

"#
)]
struct Cli {
    #[command(subcommand)]
    commands: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Run(RunArgs),
    Init(InitArgs),
    Validate(ValidateArgs),
    Config(ConfigArgs),
}

#[derive(Debug, Args)]
struct RunArgs {
    #[arg(
        short,
        long,
        required = false,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        help = "Start vetis as deamon"
    )]
    deamon: bool,
    #[arg(short, long, required = false, help = "Config file to use")]
    config: Option<String>,
    #[command(subcommand)]
    command: Option<RunCommands>,
}

#[derive(Debug, Args)]
struct InitArgs {
    #[arg(short, long, required = false, help = "Config template to use")]
    template: Option<String>,
}

#[derive(Debug, Args)]
struct ValidateArgs {
    #[arg(short, long, required = false, help = "Config file to use")]
    config: Option<String>,
}

#[derive(Debug, Args)]
struct ConfigArgs {
    #[command(subcommand)]
    command: Option<ConfigCommands>,
}

#[derive(Debug, Subcommand)]
enum ConfigCommands {
    Show,
}

#[derive(Debug, Subcommand)]
enum RunCommands {
    Front(FrontArgs),
}

#[derive(Debug, Args)]
struct FrontArgs {
    #[arg(
        short,
        long,
        required = false,
        num_args = 0..=1,
        require_equals = true,
        default_value = ".",
        default_missing_value = ".",
        help = "Root directory to serve."
    )]
    root: String,
    #[arg(
        short,
        long,
        required = false,
        num_args = 0..=1,
        require_equals = true,
        default_value = "0.0.0.0",
        default_missing_value = "0.0.0.0",
        help = "Interface to bind to."
    )]
    interface: String,
    #[arg(
        short,
        long,
        required = false,
        num_args = 0..=1,
        require_equals = true,
        default_value = "4444",
        default_missing_value = "4444",
        help = "Port to bind to."
    )]
    port: u16,
    #[arg(
        short = 'q',
        long,
        required = false,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        help = "Disable log output."
    )]
    quiet: Option<bool>,
}

#[cfg(target_family = "unix")]
pub(crate) async fn run_in_background() -> Result<(), Box<dyn Error>> {
    let mut signal = signal(SignalKind::terminate())?;
    signal.recv().await;
    println!(" ");
    Ok(())
}

#[cfg(target_family = "windows")]
pub(crate) async fn run_in_background() -> Result<(), Box<dyn Error>> {
    let mut signal = ctrl_shutdown()?;
    signal.recv().await;
    println!(" ");
    Ok(())
}

#[cfg(target_family = "unix")]
pub(crate) async fn run_in_foreground() -> Result<(), Box<dyn Error>> {
    let mut signal = signal(SignalKind::interrupt())?;
    signal.recv().await;
    println!(" ");
    Ok(())
}

#[cfg(target_family = "windows")]
pub(crate) async fn run_in_foreground() -> Result<(), Box<dyn Error>> {
    let mut signal = ctrl_c()?;
    signal.recv().await;
    println!(" ");
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Cli::parse();
    match args.commands {
        Commands::Run(args) => {
            if let Some(RunCommands::Front(args)) = args.command {
                feat::front::run(args)?;
            } else {
                feat::server::run(args)?;
            }
        }
        Commands::Init(args) => {
            // TODO: Generate a configuration file
            feat::server::init(args)?;
        }
        Commands::Config(args) => {
            // TODO: Serialize current configuration as yaml or json
            feat::server::config(args)?;
        }
        Commands::Validate(args) => {
            // TODO: Create a parser to validate configuration
            feat::server::validate(args)?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::config::parse_file;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
        time::SystemTime,
    };

    static NEXT_TEMP_FILE_ID: AtomicU64 = AtomicU64::new(0);

    fn config_with_worker_threads(value: &str) -> String {
        #[cfg(feature = "yaml-config")]
        return format!("worker_threads: {value}\nmax_blocking_threads: 4\nserver: {{}}\n");

        #[cfg(all(feature = "toml-config", not(feature = "yaml-config")))]
        return format!("worker_threads = {value}\nmax_blocking_threads = 4\n[server]\n");
    }

    #[cfg(feature = "toml-config")]
    fn toml_config_with_worker_threads(value: &str) -> String {
        format!("worker_threads = {value}\nmax_blocking_threads = 4\n[server]\n")
    }

    fn temp_file(contents: &str) -> PathBuf {
        let id = NEXT_TEMP_FILE_ID.fetch_add(1, Ordering::Relaxed);
        let timestamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("system clock must be after the Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir()
            .join(format!("vetis-server-test-{}-{timestamp}-{id}.conf", std::process::id()));
        fs::write(&path, contents).expect("temporary config file should be writable");
        path
    }

    struct TempFile(PathBuf);

    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[cfg(feature = "yaml-config")]
    #[test]
    fn parses_yaml_server_configuration() {
        let config = parse_file(&config_with_worker_threads("8")).unwrap();

        assert_eq!(config.worker_threads, 8);
        assert_eq!(config.max_blocking_threads, 4);
    }

    #[cfg(feature = "toml-config")]
    #[test]
    fn parses_toml_server_configuration() {
        let config = parse_file(&toml_config_with_worker_threads("8")).unwrap();

        assert_eq!(config.worker_threads, 8);
        assert_eq!(config.max_blocking_threads, 4);
        assert_eq!(
            config
                .server
                .workers(),
            1
        );
    }

    #[cfg(any(feature = "yaml-config", feature = "toml-config"))]
    #[test]
    fn uses_default_for_missing_environment_variable() {
        let name = "VETIS_TEST_DEFAULT_WORKER_THREADS";
        assert!(std::env::var_os(name).is_none());
        let config = parse_file(&config_with_worker_threads(&format!("$({name}:8)"))).unwrap();

        assert_eq!(config.worker_threads, 8);
    }

    #[cfg(any(feature = "yaml-config", feature = "toml-config"))]
    #[test]
    fn includes_file_contents() {
        let included = TempFile(temp_file("8"));
        let config = parse_file(&config_with_worker_threads(&format!(
            "$(include_file = {})",
            included.0.display()
        )))
        .unwrap();

        assert_eq!(config.worker_threads, 8);
    }

    #[cfg(any(feature = "yaml-config", feature = "toml-config"))]
    #[test]
    fn rejects_invalid_configuration() {
        assert!(parse_file("not a server configuration").is_err());
    }
}

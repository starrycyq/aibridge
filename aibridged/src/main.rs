use aibridged::{key_store, server, session};

use std::path::PathBuf;
use std::sync::Arc;

use clap::Parser;
use tokio::sync::Mutex;
use tracing_subscriber::EnvFilter;

use key_store::KeyStore;
use server::Daemon;
use session::SessionManager;

#[derive(Parser)]
#[command(
    name = "aibridged",
    about = "AI daemon — unified LLM gateway for all providers"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(clap::Subcommand)]
enum Commands {
    Start {
        #[arg(short, long, default_value = "0")]
        port: u16,
        #[arg(short, long)]
        data_dir: Option<PathBuf>,
    },
    KeySet {
        provider: String,
        key: String,
        #[arg(short, long)]
        base_url: Option<String>,
    },
    KeyList,
    Status,
    Stop,
}

fn default_data_dir() -> PathBuf {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".aibridged")
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();
    let data_dir = default_data_dir();

    match cli.command {
        Commands::Start { port, data_dir: dd } => {
            let dd = dd.unwrap_or(data_dir);
            std::fs::create_dir_all(&dd)?;
            let key_store = Arc::new(Mutex::new(KeyStore::new(&dd.to_string_lossy())));
            let sessions = Arc::new(Mutex::new(SessionManager::new(&dd.to_string_lossy())));
            let daemon = Daemon::new(key_store, sessions, dd);
            daemon.run(port).await?;
        }
        Commands::KeySet {
            provider,
            key,
            base_url,
        } => {
            std::fs::create_dir_all(&data_dir)?;
            let mut ks = KeyStore::new(&data_dir.to_string_lossy());
            ks.set(&provider, &key, base_url.as_deref());
            println!("Key set for provider '{}'", provider);
        }
        Commands::KeyList => {
            let ks = KeyStore::new(&data_dir.to_string_lossy());
            let keys = ks.list_masked();
            if keys.is_empty() {
                println!("No keys configured.");
            } else {
                println!("Configured API keys:");
                for (provider, masked) in &keys {
                    println!("  {}: {}", provider, masked);
                }
            }
        }
        Commands::Status => {
            let port_file = data_dir.join("port");
            match std::fs::read_to_string(&port_file) {
                Ok(port) => println!("aibridged running on port {}", port.trim()),
                Err(_) => println!("aibridged not running"),
            }
        }
        Commands::Stop => {
            let port_file = data_dir.join("port");
            match std::fs::read_to_string(&port_file) {
                Ok(port_str) => {
                    let port: u16 = port_str.trim().parse().unwrap_or(8080);
                    let client = reqwest::Client::new();
                    match client
                        .post(&format!("http://127.0.0.1:{}/stop", port))
                        .timeout(std::time::Duration::from_secs(5))
                        .send()
                        .await
                    {
                        Ok(_) => println!("Daemon stopped"),
                        Err(e) => eprintln!("Failed to stop daemon: {}", e),
                    }
                }
                Err(_) => println!("aibridged not running"),
            }
        }
    }
    Ok(())
}

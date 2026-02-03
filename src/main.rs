mod config;
mod detector;
mod executor;
mod safety;
mod sniper;
mod types;

use anyhow::Result;
use tokio::sync::mpsc;
use tracing::{error, info, Level};
use tracing_subscriber::FmtSubscriber;

use config::Config;
use detector::PoolDetector;
use executor::SwapExecutor;
use sniper::Sniper;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::INFO)
        .with_target(false)
        .with_thread_ids(false)
        .with_file(false)
        .with_line_number(false)
        .compact()
        .init();

    println!(r#"
   _____ ____  __    _____ _   _ _________ __________ 
  / ___// __ \/ /   / ___// | / /  _/ __ \/ ____/ __ \
  \__ \/ / / / /    \__ \/  |/ // // /_/ / __/ / /_/ /
 ___/ / /_/ / /___ ___/ / /|  // // ____/ /___/ _, _/ 
/____/\____/_____//____/_/ |_/___/_/   /_____/_/ |_|  
                                                      
    Lightning-fast token sniper for Solana ⚡
    "#);

    // Load configuration
    info!("Loading configuration...");
    let config = Config::from_env()?;

    // Validate config
    if config.private_key.is_empty() {
        error!("PRIVATE_KEY environment variable is required");
        std::process::exit(1);
    }

    // Initialize swap executor
    info!("Initializing swap executor...");
    let executor = SwapExecutor::new(config.clone())?;

    // Check wallet balance
    let balance = executor.get_balance().await?;
    info!("💰 Wallet balance: {:.4} SOL", balance);

    if balance < config.buy_amount_sol {
        error!(
            "Insufficient balance! Need at least {:.4} SOL, have {:.4} SOL",
            config.buy_amount_sol, balance
        );
        std::process::exit(1);
    }

    // Create channel for pool detection -> sniper
    let (pool_sender, pool_receiver) = mpsc::channel(100);

    // Initialize pool detector
    let detector = PoolDetector::new(config.clone(), pool_sender);

    // Initialize sniper
    let mut sniper = Sniper::new(config.clone(), executor, pool_receiver);

    // Run detector and sniper concurrently
    info!("🚀 Starting SolSniper...");
    
    tokio::select! {
        result = detector.start() => {
            if let Err(e) = result {
                error!("Pool detector error: {}", e);
            }
        }
        result = sniper.run() => {
            if let Err(e) = result {
                error!("Sniper error: {}", e);
            }
        }
    }

    Ok(())
}

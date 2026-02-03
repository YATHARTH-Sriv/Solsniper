use serde::{Deserialize, Serialize};
use solana_sdk::pubkey::Pubkey;
use std::str::FromStr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    // RPC endpoints
    pub rpc_url: String,
    pub ws_url: String,
    pub helius_api_key: String,

    // Wallet
    pub private_key: String,

    // Snipe settings
    pub buy_amount_sol: f64,
    pub max_slippage_bps: u64,  // basis points (100 = 1%)
    pub priority_fee_lamports: u64,

    // Safety filters
    pub min_liquidity_sol: f64,
    pub max_dev_wallet_percent: f64,
    pub check_mint_authority: bool,
    pub check_freeze_authority: bool,
    pub check_honeypot: bool,

    // Auto-sell
    pub auto_sell_enabled: bool,
    pub take_profit_percent: f64,
    pub stop_loss_percent: f64,

    // Monitoring
    pub monitor_raydium: bool,
    pub monitor_meteora: bool,
    pub monitor_pumpfun: bool,

    // Jito MEV protection
    pub use_jito: bool,
    pub jito_tip_lamports: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            rpc_url: "https://api.mainnet-beta.solana.com".to_string(),
            ws_url: "wss://api.mainnet-beta.solana.com".to_string(),
            helius_api_key: String::new(),
            private_key: String::new(),
            buy_amount_sol: 0.1,
            max_slippage_bps: 500, // 5%
            priority_fee_lamports: 100_000,
            min_liquidity_sol: 5.0,
            max_dev_wallet_percent: 10.0,
            check_mint_authority: true,
            check_freeze_authority: true,
            check_honeypot: true,
            auto_sell_enabled: true,
            take_profit_percent: 100.0, // 2x
            stop_loss_percent: 50.0,    // -50%
            monitor_raydium: true,
            monitor_meteora: true,
            monitor_pumpfun: true,
            use_jito: true,
            jito_tip_lamports: 10_000,
        }
    }
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        dotenv::dotenv().ok();

        Ok(Self {
            rpc_url: std::env::var("RPC_URL")
                .unwrap_or_else(|_| "https://api.mainnet-beta.solana.com".to_string()),
            ws_url: std::env::var("WS_URL")
                .unwrap_or_else(|_| "wss://api.mainnet-beta.solana.com".to_string()),
            helius_api_key: std::env::var("HELIUS_API_KEY").unwrap_or_default(),
            private_key: std::env::var("PRIVATE_KEY").expect("PRIVATE_KEY required"),
            buy_amount_sol: std::env::var("BUY_AMOUNT_SOL")
                .unwrap_or_else(|_| "0.1".to_string())
                .parse()?,
            max_slippage_bps: std::env::var("MAX_SLIPPAGE_BPS")
                .unwrap_or_else(|_| "500".to_string())
                .parse()?,
            priority_fee_lamports: std::env::var("PRIORITY_FEE_LAMPORTS")
                .unwrap_or_else(|_| "100000".to_string())
                .parse()?,
            min_liquidity_sol: std::env::var("MIN_LIQUIDITY_SOL")
                .unwrap_or_else(|_| "5.0".to_string())
                .parse()?,
            max_dev_wallet_percent: std::env::var("MAX_DEV_WALLET_PERCENT")
                .unwrap_or_else(|_| "10.0".to_string())
                .parse()?,
            check_mint_authority: std::env::var("CHECK_MINT_AUTHORITY")
                .unwrap_or_else(|_| "true".to_string())
                .parse()?,
            check_freeze_authority: std::env::var("CHECK_FREEZE_AUTHORITY")
                .unwrap_or_else(|_| "true".to_string())
                .parse()?,
            check_honeypot: std::env::var("CHECK_HONEYPOT")
                .unwrap_or_else(|_| "true".to_string())
                .parse()?,
            auto_sell_enabled: std::env::var("AUTO_SELL_ENABLED")
                .unwrap_or_else(|_| "true".to_string())
                .parse()?,
            take_profit_percent: std::env::var("TAKE_PROFIT_PERCENT")
                .unwrap_or_else(|_| "100.0".to_string())
                .parse()?,
            stop_loss_percent: std::env::var("STOP_LOSS_PERCENT")
                .unwrap_or_else(|_| "50.0".to_string())
                .parse()?,
            monitor_raydium: std::env::var("MONITOR_RAYDIUM")
                .unwrap_or_else(|_| "true".to_string())
                .parse()?,
            monitor_meteora: std::env::var("MONITOR_METEORA")
                .unwrap_or_else(|_| "true".to_string())
                .parse()?,
            monitor_pumpfun: std::env::var("MONITOR_PUMPFUN")
                .unwrap_or_else(|_| "true".to_string())
                .parse()?,
            use_jito: std::env::var("USE_JITO")
                .unwrap_or_else(|_| "true".to_string())
                .parse()?,
            jito_tip_lamports: std::env::var("JITO_TIP_LAMPORTS")
                .unwrap_or_else(|_| "10000".to_string())
                .parse()?,
        })
    }
}

// Known program IDs
pub mod programs {
    use solana_sdk::pubkey::Pubkey;
    use std::str::FromStr;

    lazy_static::lazy_static! {
        // Raydium AMM
        pub static ref RAYDIUM_AMM_V4: Pubkey = Pubkey::from_str("675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8").unwrap();
        
        // Meteora
        pub static ref METEORA_DLMM: Pubkey = Pubkey::from_str("LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo").unwrap();
        
        // Pump.fun
        pub static ref PUMPFUN: Pubkey = Pubkey::from_str("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P").unwrap();
        
        // Jupiter
        pub static ref JUPITER_V6: Pubkey = Pubkey::from_str("JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4").unwrap();
        
        // Token programs
        pub static ref TOKEN_PROGRAM: Pubkey = Pubkey::from_str("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA").unwrap();
        pub static ref TOKEN_2022_PROGRAM: Pubkey = Pubkey::from_str("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb").unwrap();
        
        // WSOL
        pub static ref WSOL: Pubkey = Pubkey::from_str("So11111111111111111111111111111111111111112").unwrap();
    }
}

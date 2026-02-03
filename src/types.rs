use serde::{Deserialize, Serialize};
use solana_sdk::pubkey::Pubkey;

/// Represents a newly detected token pool
#[derive(Debug, Clone)]
pub struct NewPool {
    pub signature: String,
    pub pool_address: Pubkey,
    pub token_mint: Pubkey,
    pub base_mint: Pubkey,  // Usually WSOL
    pub dex: DexType,
    pub initial_liquidity_sol: f64,
    pub detected_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DexType {
    Raydium,
    Meteora,
    PumpFun,
}

impl std::fmt::Display for DexType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DexType::Raydium => write!(f, "Raydium"),
            DexType::Meteora => write!(f, "Meteora"),
            DexType::PumpFun => write!(f, "Pump.fun"),
        }
    }
}

/// Token safety analysis result
#[derive(Debug, Clone)]
pub struct SafetyCheck {
    pub token_mint: Pubkey,
    pub is_safe: bool,
    pub has_mint_authority: bool,
    pub has_freeze_authority: bool,
    pub is_honeypot: bool,
    pub dev_wallet_percent: f64,
    pub total_supply: u64,
    pub decimals: u8,
    pub warnings: Vec<String>,
}

impl SafetyCheck {
    pub fn passed(&self, config: &crate::config::Config) -> bool {
        let mut passed = true;
        
        if config.check_mint_authority && self.has_mint_authority {
            passed = false;
        }
        if config.check_freeze_authority && self.has_freeze_authority {
            passed = false;
        }
        if config.check_honeypot && self.is_honeypot {
            passed = false;
        }
        if self.dev_wallet_percent > config.max_dev_wallet_percent {
            passed = false;
        }
        
        passed
    }
}

/// Jupiter swap quote
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapQuote {
    #[serde(rename = "inputMint")]
    pub input_mint: String,
    #[serde(rename = "outputMint")]
    pub output_mint: String,
    #[serde(rename = "inAmount")]
    pub in_amount: String,
    #[serde(rename = "outAmount")]
    pub out_amount: String,
    #[serde(rename = "slippageBps")]
    pub slippage_bps: u64,
    #[serde(rename = "swapMode")]
    pub swap_mode: String,
}

/// Jupiter swap transaction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapTransaction {
    #[serde(rename = "swapTransaction")]
    pub swap_transaction: String,
}

/// Position tracking
#[derive(Debug, Clone)]
pub struct Position {
    pub token_mint: Pubkey,
    pub entry_price_sol: f64,
    pub amount: u64,
    pub entry_time: chrono::DateTime<chrono::Utc>,
    pub current_price_sol: f64,
    pub pnl_percent: f64,
}

/// Helius webhook event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeliusEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    pub signature: String,
    #[serde(rename = "accountData")]
    pub account_data: Option<Vec<AccountData>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountData {
    pub account: String,
    #[serde(rename = "nativeBalanceChange")]
    pub native_balance_change: i64,
}

/// Snipe result
#[derive(Debug, Clone)]
pub enum SnipeResult {
    Success {
        signature: String,
        token_mint: Pubkey,
        amount_in_sol: f64,
        amount_out_tokens: u64,
    },
    Failed {
        reason: String,
    },
    Skipped {
        reason: String,
    },
}

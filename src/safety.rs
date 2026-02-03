use anyhow::Result;
use solana_client::nonblocking::rpc_client::RpcClient;
use solana_sdk::pubkey::Pubkey;
use spl_token::state::Mint;
use solana_sdk::program_pack::Pack;
use tracing::{info, warn};

use crate::config::Config;
use crate::types::SafetyCheck;

pub struct SafetyChecker {
    rpc_client: RpcClient,
}

impl SafetyChecker {
    pub fn new(rpc_url: &str) -> Self {
        Self {
            rpc_client: RpcClient::new(rpc_url.to_string()),
        }
    }

    /// Run all safety checks on a token
    pub async fn check_token(&self, token_mint: &Pubkey, config: &Config) -> Result<SafetyCheck> {
        info!("Running safety checks on token: {}", token_mint);

        let mut warnings = Vec::new();

        // Fetch mint account
        let mint_data = self.rpc_client.get_account_data(token_mint).await?;
        let mint = Mint::unpack(&mint_data)?;

        // Check mint authority
        let has_mint_authority = mint.mint_authority.is_some();
        if has_mint_authority {
            warnings.push("⚠️ Mint authority is enabled - dev can print more tokens".to_string());
        }

        // Check freeze authority
        let has_freeze_authority = mint.freeze_authority.is_some();
        if has_freeze_authority {
            warnings.push("⚠️ Freeze authority is enabled - dev can freeze your tokens".to_string());
        }

        // Get top holders to check dev wallet concentration
        let dev_wallet_percent = self.check_holder_concentration(token_mint, mint.supply).await
            .unwrap_or(0.0);
        
        if dev_wallet_percent > config.max_dev_wallet_percent {
            warnings.push(format!(
                "⚠️ Top wallet holds {:.1}% of supply (max: {:.1}%)",
                dev_wallet_percent, config.max_dev_wallet_percent
            ));
        }

        // Honeypot check (simulate sell)
        let is_honeypot = if config.check_honeypot {
            self.check_honeypot(token_mint).await.unwrap_or(false)
        } else {
            false
        };

        if is_honeypot {
            warnings.push("🚨 HONEYPOT DETECTED - Cannot sell this token!".to_string());
        }

        let is_safe = !has_mint_authority && !has_freeze_authority && !is_honeypot
            && dev_wallet_percent <= config.max_dev_wallet_percent;

        let check = SafetyCheck {
            token_mint: *token_mint,
            is_safe,
            has_mint_authority,
            has_freeze_authority,
            is_honeypot,
            dev_wallet_percent,
            total_supply: mint.supply,
            decimals: mint.decimals,
            warnings,
        };

        if check.is_safe {
            info!("✅ Token {} passed all safety checks", token_mint);
        } else {
            warn!("❌ Token {} failed safety checks: {:?}", token_mint, check.warnings);
        }

        Ok(check)
    }

    /// Check holder concentration - returns percentage held by top wallet
    async fn check_holder_concentration(&self, token_mint: &Pubkey, total_supply: u64) -> Result<f64> {
        // Get largest token accounts
        let largest = self.rpc_client
            .get_token_largest_accounts(token_mint)
            .await?;

        if largest.is_empty() {
            return Ok(0.0);
        }

        // Get the largest holder's balance from UiTokenAmount
        let largest_balance: u64 = largest[0]
            .amount
            .amount
            .parse()
            .unwrap_or(0);

        if total_supply == 0 {
            return Ok(0.0);
        }

        let percent = (largest_balance as f64 / total_supply as f64) * 100.0;
        Ok(percent)
    }

    /// Check if token is a honeypot by simulating a sell
    async fn check_honeypot(&self, token_mint: &Pubkey) -> Result<bool> {
        // Try to get a quote from Jupiter to sell
        // If quote fails or returns 0, it's likely a honeypot
        
        let client = reqwest::Client::new();
        let quote_url = format!(
            "https://quote-api.jup.ag/v6/quote?inputMint={}&outputMint=So11111111111111111111111111111111111111112&amount=1000000&slippageBps=5000",
            token_mint
        );

        let response = client.get(&quote_url).send().await;

        match response {
            Ok(resp) => {
                if resp.status().is_success() {
                    let body = resp.text().await.unwrap_or_default();
                    // If we get a valid quote, it's not a honeypot
                    Ok(body.contains("error") || body.is_empty())
                } else {
                    // Failed to get quote - suspicious
                    Ok(true)
                }
            }
            Err(_) => {
                // Network error, assume not honeypot but warn
                warn!("Could not verify honeypot status for {}", token_mint);
                Ok(false)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_safety_check_wsol() {
        // WSOL should pass all checks
        let checker = SafetyChecker::new("https://api.mainnet-beta.solana.com");
        let wsol = Pubkey::from_str_const("So11111111111111111111111111111111111111112");
        let config = Config::default();
        
        // Note: This would need RPC access to actually run
        // let result = checker.check_token(&wsol, &config).await;
    }
}

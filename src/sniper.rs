use anyhow::Result;
use solana_sdk::pubkey::Pubkey;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};
use tracing::{error, info, warn};

use crate::config::Config;
use crate::executor::SwapExecutor;
use crate::safety::SafetyChecker;
use crate::types::{NewPool, Position, SnipeResult};

pub struct Sniper {
    config: Config,
    executor: Arc<SwapExecutor>,
    safety_checker: SafetyChecker,
    positions: Arc<RwLock<HashMap<Pubkey, Position>>>,
    pool_receiver: mpsc::Receiver<NewPool>,
}

impl Sniper {
    pub fn new(
        config: Config,
        executor: SwapExecutor,
        pool_receiver: mpsc::Receiver<NewPool>,
    ) -> Self {
        let safety_checker = SafetyChecker::new(&config.rpc_url);

        Self {
            config,
            executor: Arc::new(executor),
            safety_checker,
            positions: Arc::new(RwLock::new(HashMap::new())),
            pool_receiver,
        }
    }

    /// Main sniper loop - waits for new pools and attempts to snipe
    pub async fn run(&mut self) -> Result<()> {
        info!("⚡ Sniper armed and ready!");
        info!(
            "💰 Buy amount: {} SOL | Max slippage: {}%",
            self.config.buy_amount_sol,
            self.config.max_slippage_bps as f64 / 100.0
        );

        // Start position monitor in background
        let positions = self.positions.clone();
        let executor = self.executor.clone();
        let config = self.config.clone();
        
        tokio::spawn(async move {
            if let Err(e) = Self::monitor_positions(positions, executor, config).await {
                error!("Position monitor error: {}", e);
            }
        });

        // Process incoming pools
        while let Some(pool) = self.pool_receiver.recv().await {
            let result = self.process_pool(pool).await;
            
            match result {
                SnipeResult::Success { signature, token_mint, amount_in_sol, amount_out_tokens } => {
                    info!(
                        "🎯 SNIPED! {} | {} SOL -> {} tokens | Tx: {}",
                        token_mint, amount_in_sol, amount_out_tokens, signature
                    );
                }
                SnipeResult::Failed { reason } => {
                    error!("❌ Snipe failed: {}", reason);
                }
                SnipeResult::Skipped { reason } => {
                    warn!("⏭️ Skipped: {}", reason);
                }
            }
        }

        Ok(())
    }

    /// Process a newly detected pool
    async fn process_pool(&mut self, pool: NewPool) -> SnipeResult {
        let start = std::time::Instant::now();

        info!(
            "🔍 Analyzing {} pool: {} | Token: {}",
            pool.dex, pool.pool_address, pool.token_mint
        );

        // Check minimum liquidity
        if pool.initial_liquidity_sol < self.config.min_liquidity_sol {
            return SnipeResult::Skipped {
                reason: format!(
                    "Liquidity too low: {:.2} SOL (min: {:.2})",
                    pool.initial_liquidity_sol, self.config.min_liquidity_sol
                ),
            };
        }

        // Run safety checks
        let safety = match self.safety_checker.check_token(&pool.token_mint, &self.config).await {
            Ok(s) => s,
            Err(e) => {
                return SnipeResult::Failed {
                    reason: format!("Safety check error: {}", e),
                };
            }
        };

        if !safety.passed(&self.config) {
            return SnipeResult::Skipped {
                reason: format!("Failed safety checks: {:?}", safety.warnings),
            };
        }

        // Execute the buy
        let signature = match self.executor.buy_token(
            &pool.token_mint,
            self.config.buy_amount_sol,
        ).await {
            Ok(sig) => sig,
            Err(e) => {
                return SnipeResult::Failed {
                    reason: format!("Swap failed: {}", e),
                };
            }
        };

        let elapsed = start.elapsed();
        info!("⚡ Snipe completed in {:?}", elapsed);

        // Track position
        let position = Position {
            token_mint: pool.token_mint,
            entry_price_sol: self.config.buy_amount_sol,
            amount: 0, // Will be updated from token balance
            entry_time: chrono::Utc::now(),
            current_price_sol: self.config.buy_amount_sol,
            pnl_percent: 0.0,
        };

        self.positions.write().await.insert(pool.token_mint, position);

        SnipeResult::Success {
            signature: signature.to_string(),
            token_mint: pool.token_mint,
            amount_in_sol: self.config.buy_amount_sol,
            amount_out_tokens: 0, // Would be parsed from tx result
        }
    }

    /// Monitor positions for take-profit and stop-loss
    async fn monitor_positions(
        positions: Arc<RwLock<HashMap<Pubkey, Position>>>,
        executor: Arc<SwapExecutor>,
        config: Config,
    ) -> Result<()> {
        if !config.auto_sell_enabled {
            return Ok(());
        }

        info!("📊 Position monitor started | TP: {}% | SL: {}%",
            config.take_profit_percent, config.stop_loss_percent);

        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;

            let positions_snapshot = positions.read().await.clone();

            for (token_mint, position) in positions_snapshot.iter() {
                // Get current price via Jupiter quote
                let current_value = Self::get_position_value(
                    &executor,
                    token_mint,
                    position.amount,
                ).await.unwrap_or(0.0);

                let pnl_percent = if position.entry_price_sol > 0.0 {
                    ((current_value - position.entry_price_sol) / position.entry_price_sol) * 100.0
                } else {
                    0.0
                };

                // Check take-profit
                if pnl_percent >= config.take_profit_percent {
                    info!(
                        "🎉 Take profit triggered for {} | PnL: {:.1}%",
                        token_mint, pnl_percent
                    );
                    
                    if let Ok(_) = executor.sell_token(token_mint, position.amount).await {
                        positions.write().await.remove(token_mint);
                    }
                }
                // Check stop-loss
                else if pnl_percent <= -config.stop_loss_percent {
                    warn!(
                        "🛑 Stop loss triggered for {} | PnL: {:.1}%",
                        token_mint, pnl_percent
                    );
                    
                    if let Ok(_) = executor.sell_token(token_mint, position.amount).await {
                        positions.write().await.remove(token_mint);
                    }
                }
            }
        }
    }

    /// Get current SOL value of a token position
    async fn get_position_value(
        executor: &SwapExecutor,
        token_mint: &Pubkey,
        amount: u64,
    ) -> Result<f64> {
        // Get quote from Jupiter to sell tokens
        let url = format!(
            "https://quote-api.jup.ag/v6/quote?inputMint={}&outputMint=So11111111111111111111111111111111111111112&amount={}",
            token_mint, amount
        );

        let client = reqwest::Client::new();
        let response: serde_json::Value = client.get(&url).send().await?.json().await?;

        let out_amount = response
            .get("outAmount")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(0.0);

        Ok(out_amount / 1_000_000_000.0)
    }
}

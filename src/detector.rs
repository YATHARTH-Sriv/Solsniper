use anyhow::Result;
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use solana_sdk::pubkey::Pubkey;
use std::str::FromStr;
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{error, info, warn};

use crate::config::{programs, Config};
use crate::types::{DexType, NewPool};

pub struct PoolDetector {
    config: Config,
    pool_sender: mpsc::Sender<NewPool>,
}

impl PoolDetector {
    pub fn new(config: Config, pool_sender: mpsc::Sender<NewPool>) -> Self {
        Self { config, pool_sender }
    }

    /// Start monitoring for new pool creation events
    pub async fn start(&self) -> Result<()> {
        info!("🔍 Starting pool detector...");

        // Use Helius enhanced websocket if API key is available
        if !self.config.helius_api_key.is_empty() {
            self.start_helius_monitor().await
        } else {
            self.start_standard_monitor().await
        }
    }

    /// Monitor using Helius enhanced websockets (faster, more reliable)
    async fn start_helius_monitor(&self) -> Result<()> {
        let ws_url = format!(
            "wss://atlas-mainnet.helius-rpc.com/?api-key={}",
            self.config.helius_api_key
        );

        info!("Connecting to Helius websocket...");

        let (ws_stream, _) = connect_async(&ws_url).await?;
        let (mut write, mut read) = ws_stream.split();

        // Subscribe to program logs for DEX programs
        let mut subscriptions = Vec::new();

        if self.config.monitor_raydium {
            subscriptions.push(json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "logsSubscribe",
                "params": [
                    {"mentions": [programs::RAYDIUM_AMM_V4.to_string()]},
                    {"commitment": "confirmed"}
                ]
            }));
            info!("📡 Subscribed to Raydium AMM V4");
        }

        if self.config.monitor_meteora {
            subscriptions.push(json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "logsSubscribe",
                "params": [
                    {"mentions": [programs::METEORA_DLMM.to_string()]},
                    {"commitment": "confirmed"}
                ]
            }));
            info!("📡 Subscribed to Meteora DLMM");
        }

        if self.config.monitor_pumpfun {
            subscriptions.push(json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "logsSubscribe",
                "params": [
                    {"mentions": [programs::PUMPFUN.to_string()]},
                    {"commitment": "confirmed"}
                ]
            }));
            info!("📡 Subscribed to Pump.fun");
        }

        // Send subscription requests
        for sub in subscriptions {
            write.send(Message::Text(sub.to_string())).await?;
        }

        info!("✅ Pool detector active - monitoring for new launches...");

        // Process incoming messages
        while let Some(msg) = read.next().await {
            match msg {
                Ok(Message::Text(text)) => {
                    if let Err(e) = self.process_log_message(&text).await {
                        warn!("Error processing message: {}", e);
                    }
                }
                Ok(Message::Ping(data)) => {
                    let _ = write.send(Message::Pong(data)).await;
                }
                Err(e) => {
                    error!("WebSocket error: {}", e);
                    break;
                }
                _ => {}
            }
        }

        Ok(())
    }

    /// Fallback: Monitor using standard Solana websocket
    async fn start_standard_monitor(&self) -> Result<()> {
        info!("Using standard Solana websocket (consider adding HELIUS_API_KEY for better performance)");

        let (ws_stream, _) = connect_async(&self.config.ws_url).await?;
        let (mut write, mut read) = ws_stream.split();

        // Subscribe to logs
        let subscribe = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "logsSubscribe",
            "params": ["all", {"commitment": "confirmed"}]
        });

        write.send(Message::Text(subscribe.to_string())).await?;

        info!("✅ Pool detector active (standard mode)");

        while let Some(msg) = read.next().await {
            match msg {
                Ok(Message::Text(text)) => {
                    if let Err(e) = self.process_log_message(&text).await {
                        warn!("Error processing message: {}", e);
                    }
                }
                Ok(Message::Ping(data)) => {
                    let _ = write.send(Message::Pong(data)).await;
                }
                Err(e) => {
                    error!("WebSocket error: {}", e);
                    break;
                }
                _ => {}
            }
        }

        Ok(())
    }

    /// Process a log message and detect pool creation
    async fn process_log_message(&self, message: &str) -> Result<()> {
        let parsed: serde_json::Value = serde_json::from_str(message)?;

        // Check if this is a notification
        if parsed.get("method").and_then(|m| m.as_str()) != Some("logsNotification") {
            return Ok(());
        }

        let result = parsed
            .get("params")
            .and_then(|p| p.get("result"))
            .and_then(|r| r.get("value"));

        let Some(value) = result else {
            return Ok(());
        };

        let signature = value
            .get("signature")
            .and_then(|s| s.as_str())
            .unwrap_or_default();

        let logs = value
            .get("logs")
            .and_then(|l| l.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        // Detect pool creation based on log patterns
        let pool = self.detect_pool_from_logs(signature, &logs).await?;

        if let Some(new_pool) = pool {
            info!(
                "🚀 NEW POOL DETECTED! {} on {} | Token: {} | Liquidity: {:.2} SOL",
                new_pool.pool_address,
                new_pool.dex,
                new_pool.token_mint,
                new_pool.initial_liquidity_sol
            );

            // Send to sniper
            if let Err(e) = self.pool_sender.send(new_pool).await {
                error!("Failed to send pool to sniper: {}", e);
            }
        }

        Ok(())
    }

    /// Detect pool creation from transaction logs
    async fn detect_pool_from_logs(
        &self,
        signature: &str,
        logs: &[&str],
    ) -> Result<Option<NewPool>> {
        let logs_str = logs.join(" ");

        // Raydium V4 pool initialization
        if logs_str.contains("Program 675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8")
            && (logs_str.contains("initialize") || logs_str.contains("Initialize"))
        {
            return self.parse_raydium_pool(signature, logs).await;
        }

        // Meteora DLMM pool creation
        if logs_str.contains("Program LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo")
            && logs_str.contains("InitializeLbPair")
        {
            return self.parse_meteora_pool(signature, logs).await;
        }

        // Pump.fun bonding curve creation
        if logs_str.contains("Program 6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P")
            && logs_str.contains("create")
        {
            return self.parse_pumpfun_pool(signature, logs).await;
        }

        Ok(None)
    }

    async fn parse_raydium_pool(&self, signature: &str, _logs: &[&str]) -> Result<Option<NewPool>> {
        // In production, parse the actual transaction to get pool details
        // For now, we'll fetch transaction details via RPC
        
        // This is a placeholder - real implementation would parse the tx
        info!("Detected Raydium pool creation: {}", signature);
        
        // TODO: Fetch and parse transaction to get:
        // - Pool address
        // - Token mint
        // - Initial liquidity
        
        Ok(None) // Placeholder
    }

    async fn parse_meteora_pool(&self, signature: &str, _logs: &[&str]) -> Result<Option<NewPool>> {
        info!("Detected Meteora pool creation: {}", signature);
        Ok(None) // Placeholder
    }

    async fn parse_pumpfun_pool(&self, signature: &str, _logs: &[&str]) -> Result<Option<NewPool>> {
        info!("Detected Pump.fun pool creation: {}", signature);
        Ok(None) // Placeholder
    }
}

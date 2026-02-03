use anyhow::Result;
use base64::Engine;
use solana_client::nonblocking::rpc_client::RpcClient;
use solana_sdk::{
    commitment_config::CommitmentConfig,
    pubkey::Pubkey,
    signature::{Keypair, Signature},
    signer::Signer,
    transaction::VersionedTransaction,
};
use tracing::{error, info, warn};

use crate::config::Config;
use crate::types::{SwapQuote, SwapTransaction};

pub struct SwapExecutor {
    rpc_client: RpcClient,
    keypair: Keypair,
    config: Config,
    http_client: reqwest::Client,
}

impl SwapExecutor {
    pub fn new(config: Config) -> Result<Self> {
        // Parse private key from base58 or byte array
        let keypair = Self::parse_keypair(&config.private_key)?;
        
        info!("Wallet loaded: {}", keypair.pubkey());

        let rpc_client = RpcClient::new_with_commitment(
            config.rpc_url.clone(),
            CommitmentConfig::confirmed(),
        );

        Ok(Self {
            rpc_client,
            keypair,
            config,
            http_client: reqwest::Client::new(),
        })
    }

    fn parse_keypair(private_key: &str) -> Result<Keypair> {
        // Try base58 first
        if let Ok(bytes) = bs58::decode(private_key).into_vec() {
            if bytes.len() == 64 {
                return Ok(Keypair::from_bytes(&bytes)?);
            }
        }

        // Try JSON array
        if let Ok(bytes) = serde_json::from_str::<Vec<u8>>(private_key) {
            if bytes.len() == 64 {
                return Ok(Keypair::from_bytes(&bytes)?);
            }
        }

        anyhow::bail!("Invalid private key format. Use base58 or JSON byte array.")
    }

    /// Execute a buy swap via Jupiter
    pub async fn buy_token(
        &self,
        token_mint: &Pubkey,
        amount_sol: f64,
    ) -> Result<Signature> {
        let amount_lamports = (amount_sol * 1_000_000_000.0) as u64;

        info!(
            "🔄 Buying {} SOL worth of {}",
            amount_sol, token_mint
        );

        // Get quote from Jupiter
        let quote = self.get_quote(
            &crate::config::programs::WSOL,
            token_mint,
            amount_lamports,
        ).await?;

        info!(
            "📊 Quote: {} SOL -> {} tokens",
            amount_sol,
            quote.out_amount
        );

        // Get swap transaction
        let swap_tx = self.get_swap_transaction(&quote).await?;

        // Execute transaction
        let signature = self.execute_swap(swap_tx).await?;

        info!("✅ Buy executed: {}", signature);

        Ok(signature)
    }

    /// Execute a sell swap via Jupiter
    pub async fn sell_token(
        &self,
        token_mint: &Pubkey,
        amount_tokens: u64,
    ) -> Result<Signature> {
        info!(
            "🔄 Selling {} tokens of {}",
            amount_tokens, token_mint
        );

        // Get quote from Jupiter (token -> SOL)
        let quote = self.get_quote(
            token_mint,
            &crate::config::programs::WSOL,
            amount_tokens,
        ).await?;

        info!(
            "📊 Quote: {} tokens -> {} SOL",
            amount_tokens,
            quote.out_amount.parse::<f64>().unwrap_or(0.0) / 1_000_000_000.0
        );

        // Get swap transaction
        let swap_tx = self.get_swap_transaction(&quote).await?;

        // Execute transaction
        let signature = self.execute_swap(swap_tx).await?;

        info!("✅ Sell executed: {}", signature);

        Ok(signature)
    }

    /// Get quote from Jupiter API
    async fn get_quote(
        &self,
        input_mint: &Pubkey,
        output_mint: &Pubkey,
        amount: u64,
    ) -> Result<SwapQuote> {
        let url = format!(
            "https://quote-api.jup.ag/v6/quote?inputMint={}&outputMint={}&amount={}&slippageBps={}",
            input_mint,
            output_mint,
            amount,
            self.config.max_slippage_bps
        );

        let response = self.http_client
            .get(&url)
            .send()
            .await?
            .json::<SwapQuote>()
            .await?;

        Ok(response)
    }

    /// Get swap transaction from Jupiter API
    async fn get_swap_transaction(&self, quote: &SwapQuote) -> Result<SwapTransaction> {
        let url = "https://quote-api.jup.ag/v6/swap";

        let body = serde_json::json!({
            "quoteResponse": quote,
            "userPublicKey": self.keypair.pubkey().to_string(),
            "wrapAndUnwrapSol": true,
            "dynamicComputeUnitLimit": true,
            "prioritizationFeeLamports": self.config.priority_fee_lamports,
        });

        let response = self.http_client
            .post(url)
            .json(&body)
            .send()
            .await?
            .json::<SwapTransaction>()
            .await?;

        Ok(response)
    }

    /// Execute the swap transaction
    async fn execute_swap(&self, swap_tx: SwapTransaction) -> Result<Signature> {
        // Decode the transaction
        let tx_bytes = base64::engine::general_purpose::STANDARD
            .decode(&swap_tx.swap_transaction)?;
        
        let mut transaction: VersionedTransaction = bincode::deserialize(&tx_bytes)?;

        // Sign the transaction
        let recent_blockhash = self.rpc_client.get_latest_blockhash().await?;
        
        // For versioned transactions, we need to create a new signed transaction
        let signed_tx = VersionedTransaction::try_new(
            transaction.message,
            &[&self.keypair],
        )?;

        // Send via Jito if enabled, otherwise standard RPC
        let signature = if self.config.use_jito {
            self.send_via_jito(&signed_tx).await?
        } else {
            self.rpc_client.send_and_confirm_transaction(&signed_tx).await?
        };

        Ok(signature)
    }

    /// Send transaction via Jito for MEV protection
    async fn send_via_jito(&self, transaction: &VersionedTransaction) -> Result<Signature> {
        // Jito bundle endpoint
        let jito_url = "https://mainnet.block-engine.jito.wtf/api/v1/transactions";

        let tx_bytes = bincode::serialize(transaction)?;
        let tx_base64 = base64::engine::general_purpose::STANDARD.encode(&tx_bytes);

        let body = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "sendTransaction",
            "params": [tx_base64, {"encoding": "base64"}]
        });

        let response: serde_json::Value = self.http_client
            .post(jito_url)
            .json(&body)
            .send()
            .await?
            .json()
            .await?;

        if let Some(error) = response.get("error") {
            warn!("Jito error, falling back to standard RPC: {:?}", error);
            return Ok(self.rpc_client.send_and_confirm_transaction(transaction).await?);
        }

        let sig_str = response
            .get("result")
            .and_then(|r| r.as_str())
            .ok_or_else(|| anyhow::anyhow!("Invalid Jito response"))?;

        Ok(sig_str.parse()?)
    }

    /// Get wallet SOL balance
    pub async fn get_balance(&self) -> Result<f64> {
        let balance = self.rpc_client.get_balance(&self.keypair.pubkey()).await?;
        Ok(balance as f64 / 1_000_000_000.0)
    }

    /// Get token balance
    pub async fn get_token_balance(&self, token_mint: &Pubkey) -> Result<u64> {
        let token_accounts = self.rpc_client
            .get_token_accounts_by_owner(
                &self.keypair.pubkey(),
                solana_client::rpc_request::TokenAccountsFilter::Mint(*token_mint),
            )
            .await?;

        if token_accounts.is_empty() {
            return Ok(0);
        }

        // Parse the balance from the first account
        let account_data = &token_accounts[0].account.data;
        // In production, properly deserialize the token account
        Ok(0) // Placeholder
    }

    pub fn pubkey(&self) -> Pubkey {
        self.keypair.pubkey()
    }
}

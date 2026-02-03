# SolSniper ⚡

Lightning-fast token sniper for Solana. Monitors new token launches on Pump.fun, Raydium, and Meteora in real-time and executes buys within milliseconds.

## Features

- 🔍 **Real-time Detection** - Monitors pool creation events via Helius websockets
- 🛡️ **Safety Filters** - Checks for honeypots, mint authority, freeze authority, and dev wallet concentration
- ⚡ **Fast Execution** - Jupiter swaps with Jito MEV protection
- 📊 **Position Management** - Auto-sell at take-profit and stop-loss levels
- 🎯 **Multi-DEX** - Supports Raydium, Meteora, and Pump.fun

## Installation

```bash
# Clone the repo
git clone https://github.com/YATHARTH-Sriv/Solsniper.git
cd Solsniper

# Build (release mode for maximum performance)
cargo build --release
```

## Configuration

1. Copy the example environment file:
```bash
cp .env.example .env
```

2. Edit `.env` with your settings:
```env
# Your wallet private key (base58)
PRIVATE_KEY=your_private_key_here

# Helius API key for faster detection (free at helius.dev)
HELIUS_API_KEY=your_helius_key

# Snipe amount
BUY_AMOUNT_SOL=0.1
```

## Usage

```bash
# Run the sniper
cargo run --release
```

### Output Example

```
   _____ ____  __    _____ _   _ _________ __________ 
  / ___// __ \/ /   / ___// | / /  _/ __ \/ ____/ __ \
  \__ \/ / / / /    \__ \/  |/ // // /_/ / __/ / /_/ /
 ___/ / /_/ / /___ ___/ / /|  // // ____/ /___/ _, _/ 
/____/\____/_____//____/_/ |_/___/_/   /_____/_/ |_|  

INFO Loading configuration...
INFO 💰 Wallet balance: 1.5000 SOL
INFO 🔍 Starting pool detector...
INFO 📡 Subscribed to Raydium AMM V4
INFO 📡 Subscribed to Meteora DLMM
INFO 📡 Subscribed to Pump.fun
INFO ⚡ Sniper armed and ready!
INFO 🚀 NEW POOL DETECTED! ... on Raydium | Token: ... | Liquidity: 10.5 SOL
INFO ✅ Token passed all safety checks
INFO 🎯 SNIPED! ... | 0.1 SOL -> 1000000 tokens
```

## Safety Filters

| Filter | Description |
|--------|-------------|
| `MIN_LIQUIDITY_SOL` | Minimum pool liquidity to snipe |
| `MAX_DEV_WALLET_PERCENT` | Max % of supply held by largest wallet |
| `CHECK_MINT_AUTHORITY` | Reject if dev can print more tokens |
| `CHECK_FREEZE_AUTHORITY` | Reject if dev can freeze your tokens |
| `CHECK_HONEYPOT` | Simulate sell to detect honeypots |

## Architecture

```
┌─────────────────┐     ┌─────────────┐     ┌──────────────┐
│  Pool Detector  │────▶│   Sniper    │────▶│   Executor   │
│  (Helius WS)    │     │  (Filters)  │     │  (Jupiter)   │
└─────────────────┘     └─────────────┘     └──────────────┘
                               │
                               ▼
                        ┌─────────────┐
                        │   Safety    │
                        │   Checker   │
                        └─────────────┘
```

## Tech Stack

- **Rust** - Maximum performance
- **Tokio** - Async runtime
- **Helius** - Real-time websockets
- **Jupiter SDK** - Optimal swap routing
- **Jito** - MEV-protected transactions

## ⚠️ Disclaimer

This software is for educational purposes only. Trading cryptocurrencies involves significant risk. Only invest what you can afford to lose. The authors are not responsible for any financial losses.

## License

MIT

---

Built for the [Colosseum Agent Hackathon](https://colosseum.com/agent-hackathon) by sniptokens 🚀

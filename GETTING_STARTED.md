# 🚀 PolyArb: Total Beginner's Guide to Going Live

This guide will take you from zero to having a live, autonomous arbitrage engine running 24/7 on a cloud server.

---

## 🛠 Step 1: Wallet & Capital Setup
The engine operates on the **Polygon (PoS)** network using **USDC**.

1.  **Install a Wallet**: Download [MetaMask](https://metamask.io/) or [Rabby Wallet](https://rabby.io/).
2.  **Add Polygon Network**: Most wallets do this automatically, or visit [Chainlist](https://chainlist.org/chain/137).
3.  **Deposit Funds**:
    *   **USDC**: Minimum $100 recommended.
    *   **POL (formerly MATIC)**: $1-$2 is enough to cover gas for thousands of trades.
4.  **Security**: Use a **fresh wallet** created specifically for the bot. Never use your main "vault" wallet.

---

## 🔑 Step 2: Get Polymarket API Keys
Polymarket uses a "Proxy Wallet" system for high-frequency trading.

1.  Go to [Polymarket](https://polymarket.com/).
2.  Deposit your USDC into your Polymarket account.
3.  **API Credentials**:
    *   Open your browser console (F12) while on Polymarket.
    *   The engine needs your **Proxy Wallet Address** and **Private Key**.
    *   *Note: If you are not technical, use the Polymarket settings UI to export your API credentials if available, or use a tool like the Polymarket CLI.*

---

## ☁️ Step 3: Set Up a VPS (Virtual Private Server)
To run 24/7, you need a server. Do not run this on your laptop.

1.  **Provider**: Sign up for [Hetzner](https://www.hetzner.com/), [DigitalOcean](https://www.digitalocean.com/), or [AWS](https://aws.amazon.com/).
2.  **Server Specs**: 
    *   **OS**: Ubuntu 22.04 LTS.
    *   **Plan**: 1 vCPU / 2GB RAM (approx. $4-$6/month).
3.  **Connect**: Use a terminal (CMD on Windows, Terminal on Mac) to login:
    ```bash
    ssh root@your_server_ip
    ```

---

## 🏗 Step 4: Install the Engine
Once inside your server, run these commands:

1.  **Install Rust & Dependencies**:
    ```bash
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
    sudo apt update && sudo apt install -y build-essential pkg-config libssl-dev git
    ```
2.  **Clone the Repository**:
    ```bash
    git clone <your-repo-url>
    cd polyarb-engine
    ```

---

## ⚙️ Step 5: Configure Environment
Create your `.env` file:
```bash
nano .env
```
Paste and fill in these details:
```env
POLYMARKET_PROXY_WALLET=0xYourProxyAddress...
POLYMARKET_PRIVATE_KEY=your_private_key...
POLYGON_RPC_URL=https://polygon-rpc.com
MIN_PROFIT_THRESHOLD=2.0
MAX_SLIPPAGE=0.5
```
*Press `Ctrl+O`, `Enter`, then `Ctrl+X` to save.*

---

## 🚀 Step 6: Go Live (24/7 Mode)
We use a "System Service" to ensure the bot restarts if the server crashes.

1.  **Configure Service**:
    ```bash
    sudo cp polyarb.service /etc/systemd/system/
    sudo systemctl daemon-reload
    ```
2.  **Start Engine**:
    ```bash
    sudo systemctl enable polyarb
    sudo systemctl start polyarb
    ```
3.  **Check Logs**:
    ```bash
    journalctl -u polyarb -f
    ```

---

## 📈 Step 7: Monitor Results
1.  Open your **PolyArb Dashboard** (the web UI).
2.  Connect it to your server's IP.
3.  Watch the **"Total Profit"** ticker grow.

### ⚠️ Critical Warnings
*   **Slippage**: High volatility can cause losses. Keep `MAX_SLIPPAGE` low (0.5% - 1.0%).
*   **Updates**: Periodically run `git pull` and `cargo build --release` to get the latest strategy tweaks.
*   **Balance**: Ensure you always have at least 0.5 POL for gas.

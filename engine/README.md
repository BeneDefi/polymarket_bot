# PolyArb Engine V4 - State-of-the-Art Arbitrage System

## 🚀 Overview

PolyArb Engine V4 is a sophisticated, production-grade arbitrage trading system designed for Polymarket prediction markets. This system implements **9 advanced arbitrage strategies** with institutional-grade risk management, MEV protection, and real-time monitoring.

## 🎯 Core Features

### **9 Sophisticated Arbitrage Strategies**

1. **Single-Market Arbitrage** - YES + NO < 1.00 opportunities
2. **Cross-Conditional Arbitrage** - Related markets arbitrage
3. **Multi-Outcome Arbitrage** - 3+ outcomes sum < 1
4. **NegRisk CONVERT** - Highest structural edge using NegRiskAdapter
5. **High-Probability Bond** - 95-99¢ YES or <5¢ NO strategies
6. **Latency-Based Sniping** - Mempool/order flow reaction
7. **Intra-Market Mispricing** - Sum ≠ 1, deviation > 4%
8. **End-Stage Resolution Timing** - Near-certain outcomes <24h
9. **Bundle-Based Atomic Execution** - Multi-leg atomic execution

### **Advanced Risk Management**

- **Multi-layer validation** with strategy-specific limits
- **Real-time exposure tracking** per strategy and category
- **Drawdown control** with automatic position sizing
- **Failure pattern analysis** and adaptive risk adjustment
- **Circuit breaker** protection for extreme market conditions

### **Production-Grade Execution**

- **MEV-protected bundle execution** via Flashbots and other relays
- **Atomic execution** for multi-leg arbitrage
- **Latency optimization** with adaptive routing
- **Multiple execution modes**: Simulated, Live, Bundle-only
- **Gas optimization** with dynamic pricing

### **Real-Time Monitoring**

- **Comprehensive metrics** tracking and performance analysis
- **Health monitoring** with automated alerting
- **Risk metrics** including VaR, Sharpe ratio, drawdown tracking
- **Strategy performance** analysis with attribution
- **System resource** monitoring

## 🏗️ Architecture

```
┌─────────────────┐    ┌─────────────────┐    ┌─────────────────┐
│   Frontend      │    │   API Server    │    │   Engine Core   │
│   (Next.js)     │◄──►│   (Axum)        │◄──►│   (Rust)        │
└─────────────────┘    └─────────────────┘    └─────────────────┘
                                                       │
                                              ┌────────┴────────┐
                                              │                 │
                                    ┌─────────▼─────────┐ ┌──────▼──────┐
                                    │ Strategy Engine  │ │ Risk System │
                                    │                 │ │             │
                                    └─────────┬─────────┘ └──────┬──────┘
                                              │                 │
                                    ┌─────────▼─────────┐ ┌──────▼──────┐
                                    │ Execution Engine  │ │ Monitoring  │
                                    │                 │ │             │
                                    └─────────┬─────────┘ └──────┬──────┘
                                              │                 │
                                    ┌─────────▼─────────┐ ┌──────▼──────┐
                                    │ Mempool Monitor   │ │ Latency Opt │
                                    │                 │ │             │
                                    └───────────────────┘ └─────────────┘
```

## 📊 Performance Characteristics

### **Expected Success Rates**
- **NegRisk CONVERT**: 99%+ (near risk-free)
- **High-Probability Bond**: 95%
- **End-Stage Resolution**: 92%
- **Bundle Atomic**: 97%
- **Single-Market Arbitrage**: 90%
- **Multi-Outcome Arbitrage**: 90%
- **Latency Sniping**: 78% (competitive environment)

### **Latency Targets**
- **Latency Sniping**: <15ms
- **Single Market**: <25ms
- **High-Probability Bond**: <30ms
- **End-Stage Resolution**: <35ms
- **NegRisk CONVERT**: <55ms
- **Bundle Execution**: <50ms

### **Risk Controls**
- **Maximum position size**: 3% per trade
- **Daily drawdown limit**: 15%
- **Maximum slippage**: 0.5%
- **Strategy exposure limits**: 2-5% depending on strategy
- **Category exposure limits**: 6-10% per market category

## 🛠️ Installation & Setup

### **Prerequisites**
- Rust 1.81+
- Node.js 18+
- PostgreSQL (for production analytics)
- Redis (for caching)

### **Environment Configuration**
```bash
# Copy environment template
cp .env.example .env

# Edit configuration
nano .env
```

### **Key Environment Variables**
```env
# Engine Configuration
ENGINE_API_KEY=your_secure_api_key
POLYGON_RPC_URL=https://polygon-rpc.com
POLYGON_WS_URL=wss://polygon-bor-rpc.publicnode.com

# Trading Configuration
PRIVATE_KEY=0xyour_private_key_here
NEG_RISK_ADAPTER=0xC5d563A36AE78145C45a50134d48A1215220f80a
CLOB_EXCHANGE=0x4bFb41d5B3570DeFd03C39a9A4D8dE6Bd8B8982E

# Risk Parameters
MAX_POSITION_PCT=0.03
DAILY_DRAWDOWN_LIMIT=15.0
MIN_PROFIT_THRESHOLD=0.01

# Execution Mode
DRY_RUN=true  # Set to false for live trading
```

### **Build and Run**
```bash
# Build the engine
cd engine
cargo build --release

# Run in simulation mode
cargo run

# Run in live mode (after proper setup)
DRY_RUN=false cargo run

# Or use the binary
./target/release/engine
```

### **Frontend Setup**
```bash
# Install dependencies
cd ..
npm install

# Run development server
npm run dev

# Build for production
npm run build
npm start
```

## 📈 Usage

### **1. Backtesting**
```rust
use crate::backtesting::{BacktestEngine, BacktestConfig};

let config = BacktestConfig {
    start_date: Utc::now() - Duration::days(30),
    end_date: Utc::now(),
    initial_capital: dec!(10000),
    strategies: vec![
        StrategyType::NegRiskConvert,
        StrategyType::SingleMarketArbitrage,
        StrategyType::LatencySniping,
    ],
    ..Default::default()
};

let mut engine = BacktestEngine::new(config);
let results = engine.run_backtest().await?;

println!("Total Return: {:.2}%", results.total_return_pct);
println!("Sharpe Ratio: {:.2}", results.sharpe_ratio);
println!("Max Drawdown: {:.2}%", results.max_drawdown_pct);
```

### **2. Live Trading**
```rust
// Initialize engine with live configuration
let config = EngineConfig::from_env();
let mut executor = Executor::new(config);
executor.initialize().await?;

// Set execution mode
executor.set_execution_mode(ExecutionMode::Live);

// The main engine loop will automatically:
// 1. Scan for opportunities
// 2. Validate risk parameters
// 3. Execute trades with MEV protection
// 4. Monitor performance
```

### **3. Monitoring**
```rust
// Get real-time metrics
let monitoring = MonitoringSystem::new();
let metrics = monitoring.get_metrics_summary().await;

println!("Active Strategies: {}", metrics.strategy_results.len());
println!("Current PnL: ${}", metrics.total_profit);
println!("Win Rate: {:.1}%", metrics.win_rate * 100.0);

// Get recent alerts
let alerts = monitoring.get_recent_alerts(10).await;
for alert in alerts {
    println!("{}: {}", alert.level, alert.message);
}
```

## 🔧 Configuration

### **Strategy-Specific Settings**
```rust
// Risk limits per strategy
let mut strategy_limits = HashMap::new();
strategy_limits.insert(StrategyType::NegRiskConvert, dec!(0.05)); // 5% max
strategy_limits.insert(StrategyType::LatencySniping, dec!(0.02)); // 2% max
strategy_limits.insert(StrategyType::SingleMarketArbitrage, dec!(0.03)); // 3% max
```

### **Latency Optimization**
```rust
let mut optimizer = LatencyOptimizer::new();
optimizer.optimization_settings.fast_path_threshold = 30; // <30ms use fast path
optimizer.optimization_settings.bundle_timeout = 3000; // 3s bundle timeout
optimizer.optimization_settings.circuit_breaker_threshold = 0.7; // 70% failure rate
```

### **Alert Thresholds**
```rust
let thresholds = AlertThresholds {
    max_drawdown_percent: 10.0,
    min_success_rate: 0.8,
    max_latency_ms: 200.0,
    max_error_rate: 0.05,
    ..Default::default()
};
```

## 📊 API Endpoints

### **Core Endpoints**
- `GET /markets` - Get all active markets
- `GET /opportunities` - Get current arbitrage opportunities
- `GET /executions` - Get recent execution history
- `GET /stats` - Get engine performance statistics
- `POST /toggle` - Enable/disable auto-execution

### **Advanced Endpoints**
- `GET /monitoring/metrics` - Detailed performance metrics
- `GET /monitoring/alerts` - Recent system alerts
- `GET /risk/positions` - Current risk exposure
- `GET /latency/performance` - Latency statistics
- `POST /backtest/run` - Run backtest analysis

## 🚨 Risk Management

### **Multi-Layer Protection**
1. **Pre-Trade Validation**: Liquidity, slippage, exposure checks
2. **Real-Time Monitoring**: Drawdown, concentration, failure patterns
3. **Automatic Controls**: Position sizing, daily limits, circuit breakers
4. **Post-Trade Analysis**: Performance attribution, strategy optimization

### **Key Risk Metrics**
- **Value at Risk (VaR)**: 95% and 99% confidence levels
- **Maximum Drawdown**: Real-time tracking with alerts
- **Sharpe Ratio**: Risk-adjusted performance measurement
- **Success Rate**: Per-strategy win rate tracking
- **Exposure Limits**: Per-strategy and per-category caps

## 🔍 Monitoring & Alerting

### **System Health**
- **Memory Usage**: Alert if >1GB
- **CPU Usage**: Alert if >80%
- **Network Latency**: Monitor RPC endpoint performance
- **Error Rate**: Alert if >5%

### **Performance Alerts**
- **High Latency**: Alert if execution >200ms
- **Failed Trades**: Alert on execution failures
- **Drawdown**: Alert if >10% drawdown
- **Low Success Rate**: Alert if <80% success rate

### **Notification Channels**
- **Email**: Critical alerts
- **Slack**: Real-time notifications
- **Discord**: Community updates
- **Webhook**: Custom integrations

## 🧪 Testing

### **Unit Tests**
```bash
cargo test --lib
```

### **Integration Tests**
```bash
cargo test --test integration
```

### **Backtesting**
```bash
# Run comprehensive backtest
cargo run --bin backtester -- --start-date 2024-01-01 --end-date 2024-12-31

# Strategy-specific backtest
cargo run --bin backtester -- --strategy neg-risk-convert --days 30
```

### **Load Testing**
```bash
# Test under high load
cargo run --bin load_test -- --concurrent-requests 1000 --duration 300
```

## 📚 Advanced Features

### **MEV Protection**
- **Bundle Execution**: Atomic multi-transaction execution
- **Private Mempool**: Direct relay submission
- **Gas Optimization**: Dynamic gas pricing
- **Tip Calculation**: Optimal bundle tipping

### **Latency Optimization**
- **Adaptive Routing**: Fastest endpoint selection
- **Connection Pooling**: Reused connections
- **Parallel Execution**: Concurrent opportunity processing
- **Circuit Breakers**: Automatic failover

### **Strategy Optimization**
- **Machine Learning**: Pattern recognition
- **Parameter Tuning**: Automated optimization
- **A/B Testing**: Strategy comparison
- **Performance Attribution**: Detailed analysis

## 🚀 Deployment

### **Docker Deployment**
```bash
# Build Docker image
docker build -t polyarb-engine .

# Run with environment file
docker run --env-file .env polyarb-engine
```

### **Kubernetes Deployment**
```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: polyarb-engine
spec:
  replicas: 2
  selector:
    matchLabels:
      app: polyarb-engine
  template:
    metadata:
      labels:
        app: polyarb-engine
    spec:
      containers:
      - name: engine
        image: polyarb-engine:latest
        envFrom:
          - secretRef:
              name: polyarb-secrets
        resources:
          requests:
            memory: "512Mi"
            cpu: "250m"
          limits:
            memory: "2Gi"
            cpu: "1000m"
```

### **Production Considerations**
- **High Availability**: Multiple instances with load balancing
- **Database**: PostgreSQL for analytics and history
- **Redis**: For caching and session management
- **Monitoring**: Prometheus + Grafana dashboard
- **Logging**: ELK stack for log aggregation

## 🤝 Contributing

1. Fork the repository
2. Create a feature branch
3. Implement your changes with tests
4. Run the test suite
5. Submit a pull request

### **Development Guidelines**
- Follow Rust best practices
- Add comprehensive tests
- Update documentation
- Use meaningful commit messages
- Ensure code coverage >80%

## 📄 License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## ⚠️ Disclaimer

**WARNING**: This is sophisticated trading software that involves financial risk. 

- **Start in simulation mode** until thoroughly tested
- **Never risk more than you can afford to lose**
- **Understand all strategies before deployment**
- **Monitor systems continuously in production**
- **Keep private keys secure at all times**

The authors are not responsible for any financial losses incurred while using this software.

## 🆘 Support

- **Documentation**: [docs/](docs/)
- **Issues**: [GitHub Issues](https://github.com/your-repo/polyarb/issues)
- **Discord**: [Community Server](https://discord.gg/polyarb)
- **Email**: support@polyarb.com

---

**Built with ❤️ for the decentralized prediction market ecosystem**

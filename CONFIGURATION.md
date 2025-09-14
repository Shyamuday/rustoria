# ⚙️ Trading System v2 - Configuration Guide

> Complete guide to configure the Trading System v2 for optimal performance and security.

---

## 📋 **Table of Contents**

- [Credentials Configuration](#credentials-configuration)
- [System Configuration](#system-configuration)
- [Strategy Configuration](#strategy-configuration)
- [Risk Management Configuration](#risk-management-configuration)
- [Performance Configuration](#performance-configuration)
- [Environment Variables](#environment-variables)
- [Advanced Configuration](#advanced-configuration)

---

## 🔐 **Credentials Configuration**

### **1.1 API Credentials Setup**

#### **Kite Connect API Setup**

1. **Create Kite Connect App**

   - Go to [Kite Connect Developer Console](https://developers.kite.trade/apps)
   - Create a new app
   - Note down your `API Key` and `API Secret`

2. **Generate Access Token**

   ```bash
   # Use the Kite Connect login flow to get access token
   # This will redirect you to Kite login
   # After login, you'll get the access token
   ```

3. **Configure Credentials File**
   ```json
   {
     "api_key": "your_api_key_here",
     "api_secret": "your_api_secret_here",
     "access_token": "your_access_token_here",
     "redirect_url": "https://kite.trade/connect/login?api_key=your_api_key",
     "base_url": "https://api.kite.trade",
     "websocket_url": "wss://ws.kite.trade"
   }
   ```

#### **Security Best Practices**

```bash
# Set proper file permissions
chmod 600 trading_credentials.json

# Never commit credentials to version control
echo "trading_credentials.json" >> .gitignore

# Use environment variables for sensitive data (alternative)
export KITE_API_KEY="your_api_key"
export KITE_API_SECRET="your_api_secret"
export KITE_ACCESS_TOKEN="your_access_token"
```

### **1.2 Token List Configuration**

#### **Trading Tokens Setup**

```json
// trading_tokens.json
[
  {
    "token": 738561,
    "symbol": "RELIANCE",
    "name": "Reliance Industries Ltd.",
    "exchange": "NSE",
    "instrument_type": "EQUITY"
  },
  {
    "token": 2953217,
    "symbol": "TCS",
    "name": "Tata Consultancy Services Ltd.",
    "exchange": "NSE",
    "instrument_type": "EQUITY"
  }
]
```

#### **Bulk Token Management**

```bash
# Download latest token list from Kite
curl -H "Authorization: token your_api_key:your_access_token" \
     "https://api.kite.trade/instruments" > instruments.csv

# Convert CSV to JSON format
python3 scripts/convert_instruments.py instruments.csv > trading_tokens.json
```

---

## 🖥️ **System Configuration**

### **2.1 Directory Structure**

#### **Data Directory Setup**

```bash
# Create data directories
mkdir -p data/signals
mkdir -p data/trades
mkdir -p data/performance
mkdir -p data/logs

# Set proper permissions
chmod 755 data/
chmod 644 data/*.json
```

#### **Configuration Files**

```bash
trading-system-v2/
├── trading_credentials.json    # API credentials
├── trading_tokens.json         # Trading instruments
├── config.toml                 # System configuration
├── data/                       # Data storage
│   ├── signals/               # Signal records
│   ├── trades/                # Trade records
│   ├── performance/           # Performance metrics
│   └── logs/                  # System logs
└── logs/                      # Application logs
```

### **2.2 Logging Configuration**

#### **Basic Logging Setup**

```rust
// In src/main.rs
use tracing_subscriber::{fmt, EnvFilter};

fn init_logging() -> Result<()> {
    // Create logs directory
    std::fs::create_dir_all("logs")?;

    // Configure logging
    let file_appender = tracing_appender::rolling::daily("logs", "trading_system.log");

    let subscriber = fmt::Subscriber::builder()
        .with_env_filter(
            EnvFilter::from_default_env()
                .add_directive("trading_system=info".parse()?)
                .add_directive("tokio=warn".parse()?)
        )
        .with_writer(file_appender)
        .finish();

    tracing::subscriber::set_global_default(subscriber)?;

    Ok(())
}
```

#### **Log Levels Configuration**

```bash
# Environment-based log configuration
export RUST_LOG=trading_system=debug,tokio=info,hyper=warn

# Configuration file approach
[logging]
level = "info"
file = "logs/trading_system.log"
max_size = "10MB"
max_files = 5
```

### **2.3 Database Configuration**

#### **SQLite Configuration**

```toml
# config.toml
[database]
path = "data/trading.db"
max_connections = 10
connection_timeout = 30
enable_wal = true
```

#### **Connection Pool Setup**

```rust
use sqlx::sqlite::SqlitePoolOptions;

pub async fn create_database_pool(config: &DatabaseConfig) -> Result<SqlitePool> {
    let pool = SqlitePoolOptions::new()
        .max_connections(config.max_connections)
        .connect_timeout(Duration::from_secs(config.connection_timeout))
        .connect(&config.path)
        .await?;

    // Enable WAL mode for better performance
    sqlx::query("PRAGMA journal_mode = WAL")
        .execute(&pool)
        .await?;

    Ok(pool)
}
```

---

## 📊 **Strategy Configuration**

### **3.1 MA Crossover Strategy**

#### **Parameter Configuration**

```rust
pub struct SimpleMAStrategy {
    fast_period: usize,        // Fast MA period (default: 9)
    slow_period: usize,        // Slow MA period (default: 21)
    signal_threshold: f64,     // Minimum crossover strength (default: 0.001)
}

impl Default for SimpleMAStrategy {
    fn default() -> Self {
        Self {
            fast_period: 9,
            slow_period: 21,
            signal_threshold: 0.001,
        }
    }
}
```

#### **Optimal Parameters by Market Condition**

```rust
// Trending market (recommended for MA strategy)
let trending_config = SimpleMAStrategy {
    fast_period: 9,
    slow_period: 21,
    signal_threshold: 0.001,
};

// Volatile market (more conservative)
let volatile_config = SimpleMAStrategy {
    fast_period: 12,
    slow_period: 26,
    signal_threshold: 0.002,
};

// Sideways market (shorter periods)
let sideways_config = SimpleMAStrategy {
    fast_period: 5,
    slow_period: 13,
    signal_threshold: 0.001,
};
```

### **3.2 RSI Strategy Configuration**

#### **Parameter Tuning**

```rust
pub struct RSIStrategy {
    period: usize,             // RSI calculation period (default: 14)
    oversold: f64,            // Oversold threshold (default: 30.0)
    overbought: f64,          // Overbought threshold (default: 70.0)
    signal_threshold: f64,    // Minimum signal strength (default: 0.001)
}

// Conservative RSI (recommended)
let conservative_rsi = RSIStrategy {
    period: 14,
    oversold: 25.0,
    overbought: 75.0,
    signal_threshold: 0.002,
};

// Aggressive RSI
let aggressive_rsi = RSIStrategy {
    period: 9,
    oversold: 20.0,
    overbought: 80.0,
    signal_threshold: 0.001,
};
```

#### **RSI Strategy Optimization**

```rust
// Best performing RSI configuration (based on backtesting)
let optimal_rsi = RSIStrategy {
    period: 21,              // Longer period for stability
    oversold: 35.0,          // Less sensitive oversold
    overbought: 65.0,        // Less sensitive overbought
    signal_threshold: 0.003, // Higher threshold for quality
};
```

### **3.3 Multi-Strategy Configuration**

#### **Strategy Portfolio Setup**

```rust
pub struct StrategyPortfolio {
    strategies: Vec<Box<dyn Strategy + Send + Sync>>,
    weights: HashMap<String, f64>,
}

impl StrategyPortfolio {
    pub fn new() -> Self {
        let mut portfolio = Self {
            strategies: Vec::new(),
            weights: HashMap::new(),
        };

        // Add MA strategy with 60% weight
        portfolio.add_strategy(
            Box::new(SimpleMAStrategy::default()),
            0.6
        );

        // Add RSI strategy with 40% weight
        portfolio.add_strategy(
            Box::new(RSIStrategy::default()),
            0.4
        );

        portfolio
    }

    pub fn add_strategy(&mut self, strategy: Box<dyn Strategy + Send + Sync>, weight: f64) {
        let name = strategy.name().to_string();
        self.strategies.push(strategy);
        self.weights.insert(name, weight);
    }
}
```

---

## 🛡️ **Risk Management Configuration**

### **4.1 Position Sizing**

#### **Fixed Amount Sizing**

```rust
pub struct FixedAmountSizer {
    amount_per_trade: f64,    // Fixed amount per trade
}

impl FixedAmountSizer {
    pub fn calculate_quantity(&self, price: f64) -> u64 {
        (self.amount_per_trade / price) as u64
    }
}

// Example: ₹10,000 per trade
let sizer = FixedAmountSizer {
    amount_per_trade: 10000.0,
};
```

#### **Percentage-Based Sizing**

```rust
pub struct PercentageSizer {
    capital: f64,             // Total capital
    risk_per_trade: f64,      // Risk per trade (0.01 = 1%)
}

impl PercentageSizer {
    pub fn calculate_quantity(&self, price: f64, stop_loss: f64) -> u64 {
        let risk_amount = self.capital * self.risk_per_trade;
        let risk_per_share = (price - stop_loss).abs();

        if risk_per_share == 0.0 {
            return 0;
        }

        (risk_amount / risk_per_share) as u64
    }
}

// Example: 2% risk per trade on ₹1,00,000 capital
let sizer = PercentageSizer {
    capital: 100000.0,
    risk_per_trade: 0.02,
};
```

#### **Kelly Criterion Sizing**

```rust
pub struct KellySizer {
    capital: f64,
    win_rate: f64,           // Historical win rate
    win_loss_ratio: f64,     // Average win / average loss
}

impl KellySizer {
    pub fn calculate_quantity(&self, price: f64) -> u64 {
        // Kelly formula: (bp - q) / b
        // where b = win/loss ratio, p = win rate, q = loss rate
        let b = self.win_loss_ratio;
        let p = self.win_rate;
        let q = 1.0 - p;

        if b <= 0.0 {
            return 0;
        }

        let kelly_fraction = (b * p - q) / b;

        // Use half-Kelly for safety
        let position_size = self.capital * kelly_fraction * 0.5;

        (position_size / price) as u64
    }
}
```

### **4.2 Stop Loss Configuration**

#### **Fixed Percentage Stop Loss**

```rust
pub struct FixedPercentageStopLoss {
    percentage: f64,         // Stop loss percentage (0.05 = 5%)
}

impl FixedPercentageStopLoss {
    pub fn calculate_stop_price(&self, entry_price: f64, is_long: bool) -> f64 {
        if is_long {
            entry_price * (1.0 - self.percentage)
        } else {
            entry_price * (1.0 + self.percentage)
        }
    }
}

// Example: 2% stop loss
let stop_loss = FixedPercentageStopLoss {
    percentage: 0.02,
};
```

#### **ATR-Based Stop Loss**

```rust
pub struct ATRStopLoss {
    multiplier: f64,         // ATR multiplier (default: 2.0)
    period: usize,           // ATR calculation period (default: 14)
}

impl ATRStopLoss {
    pub fn calculate_stop_price(&self, candles: &[CandleData], is_long: bool) -> f64 {
        let current_price = candles.last().unwrap().close;
        let atr = calculate_atr(candles, self.period);

        if is_long {
            current_price - (atr * self.multiplier)
        } else {
            current_price + (atr * self.multiplier)
        }
    }
}

// Example: 2x ATR stop loss
let stop_loss = ATRStopLoss {
    multiplier: 2.0,
    period: 14,
};
```

### **4.3 Risk Limits**

#### **Portfolio Risk Limits**

```rust
pub struct RiskLimits {
    max_daily_loss: f64,         // Maximum daily loss (0.05 = 5%)
    max_position_size: f64,      // Maximum position size (0.1 = 10%)
    max_open_positions: usize,   // Maximum open positions
    max_concentration: f64,      // Maximum concentration per symbol (0.2 = 20%)
}

impl RiskLimits {
    pub fn new(capital: f64) -> Self {
        Self {
            max_daily_loss: capital * 0.05,      // 5% daily loss limit
            max_position_size: capital * 0.1,     // 10% max position
            max_open_positions: 5,               // Max 5 positions
            max_concentration: capital * 0.2,    // 20% max per symbol
        }
    }

    pub fn check_daily_loss(&self, current_loss: f64) -> bool {
        current_loss < self.max_daily_loss
    }

    pub fn check_position_size(&self, position_value: f64) -> bool {
        position_value <= self.max_position_size
    }
}
```

---

## ⚡ **Performance Configuration**

### **5.1 Memory Optimization**

#### **Buffer Size Configuration**

```rust
pub struct PerformanceConfig {
    candle_buffer_size: usize,     // Candle buffer size (default: 1000)
    signal_history_size: usize,    // Signal history size (default: 100)
    market_data_cache_size: usize, // Market data cache size (default: 10000)
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self {
            candle_buffer_size: 1000,
            signal_history_size: 100,
            market_data_cache_size: 10000,
        }
    }
}
```

#### **Memory Pool Configuration**

```rust
use std::collections::VecDeque;

pub struct MemoryPool<T> {
    pool: VecDeque<T>,
    max_size: usize,
}

impl<T> MemoryPool<T> {
    pub fn new(max_size: usize) -> Self {
        Self {
            pool: VecDeque::with_capacity(max_size),
            max_size,
        }
    }

    pub fn get(&mut self) -> Option<T> {
        self.pool.pop_front()
    }

    pub fn put(&mut self, item: T) {
        if self.pool.len() < self.max_size {
            self.pool.push_back(item);
        }
    }
}
```

### **5.2 CPU Optimization**

#### **Thread Pool Configuration**

```rust
pub struct ThreadPoolConfig {
    worker_threads: usize,        // Number of worker threads
    max_blocking_threads: usize,  // Max blocking threads
}

impl Default for ThreadPoolConfig {
    fn default() -> Self {
        Self {
            worker_threads: num_cpus::get(),
            max_blocking_threads: 512,
        }
    }
}

// Configure Tokio runtime
#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() -> Result<()> {
    // Application code here
    Ok(())
}
```

#### **Async Configuration**

```rust
pub struct AsyncConfig {
    max_concurrent_requests: usize,    // Max concurrent API requests
    request_timeout: Duration,          // Request timeout
    retry_attempts: u32,               // Retry attempts
    retry_delay: Duration,             // Delay between retries
}

impl Default for AsyncConfig {
    fn default() -> Self {
        Self {
            max_concurrent_requests: 10,
            request_timeout: Duration::from_secs(30),
            retry_attempts: 3,
            retry_delay: Duration::from_millis(100),
        }
    }
}
```

### **5.3 I/O Optimization**

#### **File I/O Configuration**

```rust
pub struct FileIOConfig {
    buffer_size: usize,               // Buffer size for I/O operations
    compression_level: i32,           // Compression level (0-9)
    max_file_size: u64,               // Max file size before rotation
    enable_compression: bool,         // Enable file compression
}

impl Default for FileIOConfig {
    fn default() -> Self {
        Self {
            buffer_size: 8192,            // 8KB buffer
            compression_level: 6,         // Default compression
            max_file_size: 100 * 1024 * 1024, // 100MB
            enable_compression: true,
        }
    }
}
```

#### **Database Optimization**

```rust
pub struct DatabaseConfig {
    journal_mode: String,             // WAL, DELETE, etc.
    synchronous: String,              // NORMAL, FULL, etc.
    cache_size: i64,                  // Cache size in KB
    temp_store: String,               // MEMORY, FILE, etc.
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            journal_mode: "WAL".to_string(),
            synchronous: "NORMAL".to_string(),
            cache_size: -64000,           // 64MB cache
            temp_store: "MEMORY".to_string(),
        }
    }
}
```

---

## 🌍 **Environment Variables**

### **6.1 Development Environment**

```bash
# Logging
export RUST_LOG=trading_system=debug,tokio=info

# Database
export DATABASE_URL=sqlite:data/trading.db

# API Configuration
export KITE_API_KEY=your_api_key
export KITE_API_SECRET=your_api_secret
export KITE_ACCESS_TOKEN=your_access_token

# Performance
export RAYON_NUM_THREADS=4

# Development mode
export TRADING_SYSTEM_ENV=development
```

### **6.2 Production Environment**

```bash
# Logging
export RUST_LOG=trading_system=info,tokio=warn

# Database
export DATABASE_URL=sqlite:/var/lib/trading-system/data.db

# API Configuration (use secure methods)
# export KITE_API_KEY=...
# export KITE_API_SECRET=...
# export KITE_ACCESS_TOKEN=...

# Performance
export RAYON_NUM_THREADS=8

# Production mode
export TRADING_SYSTEM_ENV=production
```

### **6.3 Testing Environment**

```bash
# Test mode
export TRADING_SYSTEM_TEST=true

# Mock external services
export MOCK_API=true
export MOCK_WEBSOCKET=true

# Test database
export DATABASE_URL=sqlite::memory:

# Fast test execution
export RAYON_NUM_THREADS=1
```

---

## 🔧 **Advanced Configuration**

### **7.1 Circuit Breaker Pattern**

#### **API Circuit Breaker**

```rust
pub struct CircuitBreaker {
    failure_threshold: u32,          // Failures before opening
    recovery_timeout: Duration,      // Time before attempting recovery
    success_threshold: u32,          // Successes needed to close
    state: CircuitBreakerState,
    last_failure_time: Option<Instant>,
    failure_count: u32,
    success_count: u32,
}

#[derive(Debug, Clone)]
pub enum CircuitBreakerState {
    Closed,      // Normal operation
    Open,        // Failing, reject requests
    HalfOpen,    // Testing recovery
}

impl CircuitBreaker {
    pub fn call<F, Fut, T>(&mut self, operation: F) -> Result<T>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T>>,
    {
        match self.state {
            CircuitBreakerState::Closed => {
                // Execute operation
            }
            CircuitBreakerState::Open => {
                if self.should_attempt_reset() {
                    self.state = CircuitBreakerState::HalfOpen;
                    // Execute operation
                } else {
                    return Err(TradingError::CircuitBreakerOpen);
                }
            }
            CircuitBreakerState::HalfOpen => {
                // Execute operation with limited concurrency
            }
        }
    }

    fn should_attempt_reset(&self) -> bool {
        if let Some(last_failure) = self.last_failure_time {
            last_failure.elapsed() >= self.recovery_timeout
        } else {
            false
        }
    }
}
```

### **7.2 Rate Limiting**

#### **API Rate Limiter**

```rust
use std::collections::HashMap;
use tokio::sync::Mutex;
use tokio::time::{Instant, Duration};

pub struct RateLimiter {
    requests: Mutex<HashMap<String, Vec<Instant>>>,
    max_requests: u64,
    window: Duration,
}

impl RateLimiter {
    pub fn new(max_requests: u64, window_seconds: u64) -> Self {
        Self {
            requests: Mutex::new(HashMap::new()),
            max_requests,
            window: Duration::from_secs(window_seconds),
        }
    }

    pub async fn check_rate_limit(&self, key: &str) -> bool {
        let mut requests = self.requests.lock().await;
        let now = Instant::now();

        let user_requests = requests.entry(key.to_string())
            .or_insert_with(Vec::new);

        // Remove old requests outside the window
        user_requests.retain(|&time| now.duration_since(time) < self.window);

        // Check if under limit
        if user_requests.len() >= self.max_requests as usize {
            return false; // Rate limit exceeded
        }

        // Add current request
        user_requests.push(now);
        true
    }
}
```

### **7.3 Health Monitoring**

#### **System Health Checks**

```rust
#[derive(Debug, Serialize, Deserialize)]
pub struct SystemHealth {
    pub status: HealthStatus,
    pub timestamp: DateTime<Utc>,
    pub checks: HashMap<String, HealthCheck>,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct HealthCheck {
    pub status: HealthStatus,
    pub message: Option<String>,
    pub duration: Duration,
}

pub struct HealthMonitor {
    checks: Vec<Box<dyn HealthCheck + Send + Sync>>,
}

#[async_trait]
pub trait HealthCheck {
    fn name(&self) -> &str;
    async fn check(&self) -> HealthCheck;
}

impl HealthMonitor {
    pub async fn check_health(&self) -> SystemHealth {
        let mut checks = HashMap::new();
        let mut overall_status = HealthStatus::Healthy;

        for check in &self.checks {
            let result = check.check().await;
            checks.insert(check.name().to_string(), result.clone());

            if matches!(result.status, HealthStatus::Unhealthy) {
                overall_status = HealthStatus::Unhealthy;
            } else if matches!(result.status, HealthStatus::Degraded) &&
                      matches!(overall_status, HealthStatus::Healthy) {
                overall_status = HealthStatus::Degraded;
            }
        }

        SystemHealth {
            status: overall_status,
            timestamp: Utc::now(),
            checks,
        }
    }
}
```

### **7.4 Configuration Validation**

#### **Configuration Validator**

```rust
pub trait ConfigValidator {
    fn validate(&self) -> Result<(), Vec<String>>;
}

impl ConfigValidator for TradingConfig {
    fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();

        // Validate API credentials
        if self.api_key.is_empty() {
            errors.push("API key is required".to_string());
        }

        if self.api_secret.is_empty() {
            errors.push("API secret is required".to_string());
        }

        if self.access_token.is_empty() {
            errors.push("Access token is required".to_string());
        }

        // Validate risk parameters
        if self.risk_per_trade <= 0.0 || self.risk_per_trade > 0.1 {
            errors.push("Risk per trade must be between 0 and 10%".to_string());
        }

        // Validate strategy parameters
        if let Some(ma_config) = &self.ma_strategy {
            if ma_config.fast_period >= ma_config.slow_period {
                errors.push("Fast MA period must be less than slow MA period".to_string());
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}
```

---

## 📋 **Configuration Checklist**

### **8.1 Pre-Launch Checklist**

- [ ] API credentials configured and tested
- [ ] Trading tokens list updated
- [ ] Risk parameters set appropriately
- [ ] Strategy parameters optimized
- [ ] Logging configured
- [ ] Data directories created
- [ ] System health checks passing

### **8.2 Production Readiness**

- [ ] Configuration validated
- [ ] Backup procedures in place
- [ ] Monitoring systems configured
- [ ] Emergency stop procedures documented
- [ ] Recovery procedures tested

### **8.3 Performance Tuning**

- [ ] Memory usage optimized
- [ ] CPU utilization monitored
- [ ] I/O operations optimized
- [ ] Database queries optimized
- [ ] Network requests optimized

---

This configuration guide provides comprehensive setup instructions for the Trading System v2. Proper configuration is crucial for optimal performance, security, and reliability of the trading system.

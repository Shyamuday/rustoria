use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use std::collections::HashMap;

use crate::shared::error::{TradingError, Result};

// Advanced Rust: Custom derive macro for trading metrics
#[macro_export]
macro_rules! trading_metric {
    ($name:ident, $field:ident: $type:ty) => {
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name {
            pub $field: $type,
            pub timestamp: DateTime<Utc>,
            pub symbol: String,
        }

        impl $name {
            pub fn new($field: $type, symbol: String) -> Self {
                Self {
                    $field,
                    timestamp: Utc::now(),
                    symbol,
                }
            }

            // Advanced method using Rust's const generics
            pub const fn is_recent(&self, _max_age_minutes: u64) -> bool {
                // This would be evaluated at compile time where possible
                true // Placeholder for demonstration
            }
        }
    };
}

// Using the macro to create trading metrics
trading_metric!(VolumeMetric, volume: u64);
trading_metric!(PriceMetric, price: f64);
trading_metric!(VolatilityMetric, volatility: f64);

// Advanced Rust: Const generics for array-based data structures
#[derive(Debug, Clone)]
pub struct PriceHistory<const N: usize> {
    pub prices: [f64; N],
    pub timestamps: [DateTime<Utc>; N],
    pub current_index: usize,
}

impl<const N: usize> PriceHistory<N> {
    pub fn new() -> Self {
        Self {
            prices: [0.0; N],
            timestamps: [Utc::now(); N], // This works in Rust!
            current_index: 0,
        }
    }

    // Zero-cost method using const generics
    pub fn add_price(&mut self, price: f64) {
        self.prices[self.current_index] = price;
        self.timestamps[self.current_index] = Utc::now();
        self.current_index = (self.current_index + 1) % N;
    }

    // Compile-time array operations
    pub fn average(&self) -> f64 {
        let sum: f64 = self.prices.iter().sum();
        sum / N as f64
    }

    // Advanced pattern: Using array methods with functional programming
    pub fn volatility(&self) -> f64 {
        let avg = self.average();
        let variance = self.prices.iter()
            .map(|&price| (price - avg).powi(2))
            .sum::<f64>() / N as f64;
        variance.sqrt()
    }
}

// Advanced Rust: Generic associated types and trait bounds
pub trait MarketDataProvider {
    type Data: Clone + Send + Sync;
    type Error: std::error::Error + Send + Sync;

    fn fetch_data(&self, symbol: &str) -> impl std::future::Future<Output = Result<Self::Data>> + Send;

    // Advanced: Associated type for strategy compatibility
    type CompatibleStrategy: TradingStrategy<Data = Self::Data>;
}

// Advanced trait with generic associated types
pub trait TradingStrategy {
    type Data;
    type Signal;

    fn analyze(&self, data: &Self::Data) -> Result<Self::Signal>;

    // Advanced: Default method implementations
    fn is_valid_signal(&self, _signal: &Self::Signal) -> bool {
        // Default implementation can be overridden
        true
    }

    // Advanced: Const methods (compile-time evaluation)
    const MIN_CONFIDENCE: f64 = 0.5;

    fn confidence_threshold(&self) -> f64 {
        Self::MIN_CONFIDENCE
    }
}

// Advanced Rust: Higher-order functions with closures
pub fn create_signal_filter<F>(threshold: f64, custom_filter: F) -> impl Fn(&TypedTradingSignal<BuyDirection>) -> bool
where
    F: Fn(&TypedTradingSignal<BuyDirection>) -> bool,
{
    move |signal: &TypedTradingSignal<BuyDirection>| {
        signal.confidence >= threshold && custom_filter(signal)
    }
}

// Advanced pattern: Builder pattern with type state
#[derive(Debug)]
pub struct SignalBuilder<State = Empty> {
    token: Option<u64>,
    symbol: Option<String>,
    price: Option<f64>,
    confidence: Option<f64>,
    reason: Option<String>,
    _state: std::marker::PhantomData<State>,
}

// Type states for builder pattern
#[derive(Debug)] pub struct Empty;
#[derive(Debug)] pub struct WithToken;
#[derive(Debug)] pub struct WithSymbol;
#[derive(Debug)] pub struct Complete;

impl Default for SignalBuilder<Empty> {
    fn default() -> Self {
        Self {
            token: None,
            symbol: None,
            price: None,
            confidence: None,
            reason: None,
            _state: std::marker::PhantomData,
        }
    }
}

impl SignalBuilder<Empty> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn token(self, token: u64) -> SignalBuilder<WithToken> {
        SignalBuilder {
            token: Some(token),
            symbol: self.symbol,
            price: self.price,
            confidence: self.confidence,
            reason: self.reason,
            _state: std::marker::PhantomData,
        }
    }
}

impl SignalBuilder<WithToken> {
    pub fn symbol(self, symbol: String) -> SignalBuilder<WithSymbol> {
        SignalBuilder {
            token: self.token,
            symbol: Some(symbol),
            price: self.price,
            confidence: self.confidence,
            reason: self.reason,
            _state: std::marker::PhantomData,
        }
    }
}

impl SignalBuilder<WithSymbol> {
    pub fn price(self, price: f64) -> Self {
        Self { price: Some(price), ..self }
    }

    pub fn confidence(self, confidence: f64) -> Self {
        Self { confidence: Some(confidence), ..self }
    }

    pub fn reason(self, reason: String) -> Self {
        Self { reason: Some(reason), ..self }
    }

    pub fn build_buy(self) -> Result<TypedTradingSignal<BuyDirection>> {
        match (self.token, self.symbol, self.price, self.confidence, self.reason) {
            (Some(token), Some(symbol), Some(price), Some(confidence), Some(reason)) => {
                Ok(TypedTradingSignal::new_buy(token, symbol, price, confidence, reason))
            }
            _ => Err(TradingError::ValidationError {
                message: "Missing required fields for buy signal".to_string(),
                field: "signal_builder".to_string(),
                value: "incomplete".to_string(),
                expected_format: "token, symbol, price, confidence, reason".to_string(),
            }),
        }
    }
}

/// Core trading models
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandleData {
    pub timestamp: DateTime<Utc>,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradableToken {
    pub symbol: String,
    pub token: u64,
    pub name: String,
    #[serde(default)]
    pub price: f64,
}

/// Kite API credentials
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KiteCredentials {
    pub api_key: String,
    pub api_secret: String,
    pub access_token: String,
    pub base_url: String,
    pub websocket_url: String,
    #[serde(default)]
    pub token_expiry: Option<DateTime<Utc>>,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub login_url: Option<String>,
}

/// Session validation and automatic refresh information
#[derive(Debug, Clone)]
pub struct SessionStatus {
    pub is_valid: bool,
    pub expires_at: Option<DateTime<Utc>>,
    pub needs_refresh: bool,
    pub reason: Option<String>,
}

/// OAuth response from Kite Connect
/// Zerodha API nested data structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthData {
    pub access_token: String,
    pub user_id: String,
    pub email: String,
    pub user_name: String,
    pub user_shortname: String,
    pub broker: String,
    pub exchanges: Vec<String>,
    pub products: Vec<String>,
    pub order_types: Vec<String>,
    pub user_type: String,
    pub login_time: String, // API returns string, we'll parse it
    pub public_token: String,
    pub refresh_token: String,
    pub enctoken: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub meta: Option<serde_json::Value>,
}

/// Zerodha API response wrapper (matches actual API format)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthResponse {
    pub status: String,
    pub data: OAuthData,
}

impl OAuthResponse {
    /// Get login time as DateTime<Utc>
    pub fn login_time(&self) -> Result<DateTime<Utc>> {
        // Parse the login_time string from API response
        match DateTime::parse_from_str(&format!("{} +05:30", self.data.login_time), "%Y-%m-%d %H:%M:%S %z") {
            Ok(dt) => Ok(dt.with_timezone(&Utc)),
            Err(_) => {
                // Fallback: try parsing without timezone
                DateTime::parse_from_str(&self.data.login_time, "%Y-%m-%d %H:%M:%S")
                    .map(|dt| dt.with_timezone(&Utc))
                    .map_err(|e| TradingError::ValidationError {
                        message: format!("Failed to parse login_time: {}", e),
                        field: "login_time".to_string(),
                        value: self.data.login_time.clone(),
                        expected_format: "YYYY-MM-DD HH:MM:SS".to_string(),
                    })
            }
        }
    }
}

/// Advanced Rust: Phantom Types for Type-Level Programming
/// Compile-time type safety for trading directions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuyDirection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SellDirection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoldDirection;

/// Phantom-typed trading signal for compile-time direction safety
#[derive(Debug, Clone)]
pub struct TypedTradingSignal<Direction = BuyDirection> {
    pub token: u64,
    pub symbol: String,
    pub price: f64,
    pub timestamp: DateTime<Utc>,
    pub reason: String,
    pub confidence: f64,
    pub order_id: Option<String>,
    // Phantom data ensures type-level programming
    _direction: std::marker::PhantomData<Direction>,
}

impl TypedTradingSignal<BuyDirection> {
    /// Create a new buy signal with compile-time type safety
    pub fn new_buy(token: u64, symbol: String, price: f64, confidence: f64, reason: String) -> Self {
        Self {
            token,
            symbol,
            price,
            timestamp: Utc::now(),
            reason,
            confidence,
            order_id: None,
            _direction: std::marker::PhantomData,
        }
    }
}

impl TypedTradingSignal<SellDirection> {
    /// Create a new sell signal with compile-time type safety
    pub fn new_sell(token: u64, symbol: String, price: f64, confidence: f64, reason: String) -> Self {
        Self {
            token,
            symbol,
            price,
            timestamp: Utc::now(),
            reason,
            confidence,
            order_id: None,
            _direction: std::marker::PhantomData,
        }
    }
}

// Zero-cost conversion between signal types using Rust's type system
impl From<TypedTradingSignal<BuyDirection>> for TypedTradingSignal<SellDirection> {
    fn from(buy_signal: TypedTradingSignal<BuyDirection>) -> Self {
        TypedTradingSignal {
            token: buy_signal.token,
            symbol: buy_signal.symbol,
            price: buy_signal.price,
            timestamp: buy_signal.timestamp,
            reason: buy_signal.reason,
            confidence: buy_signal.confidence,
            order_id: buy_signal.order_id,
            _direction: std::marker::PhantomData,
        }
    }
}

/// Advanced enum with associated data - leveraging Rust's powerful enum system
#[derive(Debug, Clone)]
pub enum AdvancedSignal {
    Buy {
        token: u64,
        symbol: String,
        entry_price: f64,
        stop_loss: f64,
        take_profit: Option<f64>,
        confidence: f64,
        timestamp: DateTime<Utc>,
    },
    Sell {
        token: u64,
        symbol: String,
        exit_price: f64,
        exit_reason: ExitReason,
        pnl: f64,
        timestamp: DateTime<Utc>,
    },
    Hold {
        token: u64,
        symbol: String,
        reason: String,
        next_check: DateTime<Utc>,
        hold_duration: std::time::Duration,
    },
}

/// Rich enum data for detailed signal information
#[derive(Debug, Clone)]
pub enum ExitReason {
    TargetReached { target_price: f64 },
    StopLossHit { stop_price: f64 },
    ManualOverride { user_reason: String },
    TimeBasedExit { holding_period: std::time::Duration },
    RiskLimitExceeded { risk_percentage: f64 },
    MarketConditionsChanged { new_signal: Box<AdvancedSignal> },
}

/// Trading signal types (legacy for backward compatibility)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SignalType {
    Buy,
    Sell,
    Hold,
}

/// Legacy trading signal structure (can be gradually replaced with TypedTradingSignal)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradingSignal {
    pub token: u64,
    pub symbol: String,
    pub signal_type: SignalType,
    pub price: f64,
    pub timestamp: DateTime<Utc>,
    pub reason: String,
    pub confidence: f64,
    pub order_id: Option<String>,
}

// Rust's powerful trait system: Generic signal processing
pub trait SignalProcessor {
    type Input;
    type Output;

    fn process(&self, input: Self::Input) -> Self::Output;
}

// Implementation of trait for different signal types
impl SignalProcessor for TypedTradingSignal<BuyDirection> {
    type Input = Vec<CandleData>;
    type Output = Option<Self>;

    fn process(&self, candles: Self::Input) -> Self::Output {
        // Advanced pattern matching with functional programming
        candles.iter()
            .rev()
            .take(5) // Look at last 5 candles
            .try_fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), candle| {
                Some((min.min(candle.low), max.max(candle.high)))
            })
            .and_then(|(support, _resistance)| {
                let last_candle = candles.last()?;
                let current_price = last_candle.close;

                // Advanced pattern matching with guards
                match current_price {
                    price if price <= support * 1.02 && self.confidence > 0.7 => {
                        Some(TypedTradingSignal::new_buy(
                            self.token,
                            self.symbol.clone(),
                            current_price,
                            self.confidence,
                            format!("Near support level: {:.2}", support)
                        ))
                    }
                    _ => None,
                }
            })
    }
}

/// Order types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OrderType {
    Market,
    Limit,
    SL,
    SLM,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OrderSide {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderRequest {
    pub token: u64,
    pub symbol: String,
    pub side: OrderSide,
    pub order_type: OrderType,
    pub quantity: u32,
    pub price: Option<f64>,
    pub trigger_price: Option<f64>,
}

/// Market data quote
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Quote {
    pub token: u64,
    pub symbol: String,
    pub last_price: f64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
    pub timestamp: DateTime<Utc>,
}

/// Position information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub token: u64,
    pub symbol: String,
    pub quantity: i32,
    pub average_price: f64,
    pub current_price: f64,
    pub pnl: f64,
    pub pnl_percentage: f64,
}

impl std::fmt::Display for SignalType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SignalType::Buy => write!(f, "BUY"),
            SignalType::Sell => write!(f, "SELL"),
            SignalType::Hold => write!(f, "HOLD"),
        }
    }
}

impl std::fmt::Display for OrderSide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OrderSide::Buy => write!(f, "BUY"),
            OrderSide::Sell => write!(f, "SELL"),
        }
    }
}

/// ===== COMPREHENSIVE SIGNAL & TRADE STORAGE STRUCTURES =====

/// Complete signal record for storage and analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalRecord {
    pub id: String,
    pub token: u64,
    pub symbol: String,
    pub signal_type: SignalType,
    pub price: f64,
    pub volume: u64,
    pub timestamp: DateTime<Utc>,
    pub strategy_name: String,
    pub confidence_score: f64,
    pub indicators: HashMap<String, f64>, // Technical indicators used
    pub market_context: MarketContext,
    pub order_id: Option<String>, // Filled when order is placed
    pub execution_status: SignalExecutionStatus,
    pub risk_metrics: SignalRiskMetrics,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SignalExecutionStatus {
    Generated,           // Signal just generated
    OrderPlaced(String), // Order ID when placed
    Executed,           // Order executed successfully
    Cancelled,          // Order cancelled
    Rejected(String),   // Order rejected with reason
    Expired,            // Signal expired without execution
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalRiskMetrics {
    pub position_size: f64,
    pub stop_loss_price: Option<f64>,
    pub take_profit_price: Option<f64>,
    pub risk_amount: f64,
    pub risk_percentage: f64,
    pub reward_ratio: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketContext {
    pub ohlc: OHLC,
    pub volume: u64,
    pub timestamp: DateTime<Utc>,
    pub market_phase: MarketPhase,
    pub volatility: f64,
    pub volume_trend: String,
    pub sector_performance: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MarketPhase {
    PreMarket,
    Opening,
    Regular,
    Closing,
    PostMarket,
    Holiday,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OHLC {
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
}

/// Complete trade record for comprehensive analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeRecord {
    pub id: String,
    pub signal_id: String, // Links to the signal that generated this trade
    pub token: u64,
    pub symbol: String,
    pub side: SignalType,
    pub strategy_name: String,

    // Entry details
    pub entry_price: f64,
    pub entry_time: DateTime<Utc>,
    pub entry_quantity: f64,
    pub entry_commission: f64,

    // Exit details (filled when trade closes)
    pub exit_price: Option<f64>,
    pub exit_time: Option<DateTime<Utc>>,
    pub exit_quantity: Option<f64>,
    pub exit_commission: Option<f64>,

    // P&L calculations
    pub realized_pnl: Option<f64>,
    pub unrealized_pnl: f64,
    pub pnl_percentage: Option<f64>,

    // Risk management
    pub stop_loss_price: Option<f64>,
    pub take_profit_price: Option<f64>,
    pub trailing_stop_price: Option<f64>,

    // Timing and duration
    pub holding_period_minutes: Option<i64>,
    pub market_conditions_entry: MarketConditions,
    pub market_conditions_exit: Option<MarketConditions>,

    // Execution details
    pub order_details: OrderDetails,
    pub execution_quality: ExecutionQuality,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketConditions {
    pub volatility: f64,
    pub volume_trend: String,
    pub market_sentiment: String,
    pub vix_level: Option<f64>,
    pub sector_performance: Option<f64>,
    pub overall_market_return: Option<f64>,
    pub bid_ask_spread: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderDetails {
    pub order_id: String,
    pub broker_order_id: Option<String>,
    pub order_type: OrderType,
    pub time_in_force: TimeInForce,
    pub iceberg_quantity: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TimeInForce {
    GTC, // Good Till Cancelled
    IOC, // Immediate or Cancel
    FOK, // Fill or Kill
    DAY, // Day order
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionQuality {
    pub slippage: f64,
    pub market_impact: f64,
    pub execution_speed_ms: i64,
    pub price_improvement: f64,
    pub partial_fills: usize,
}

/// Performance metrics for analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceMetrics {
    pub period_start: DateTime<Utc>,
    pub period_end: DateTime<Utc>,
    pub total_signals: usize,
    pub executed_signals: usize,
    pub rejected_signals: usize,

    // Trade counts
    pub total_trades: usize,
    pub winning_trades: usize,
    pub losing_trades: usize,
    pub breakeven_trades: usize,

    // P&L metrics
    pub total_pnl: f64,
    pub total_pnl_percentage: f64,
    pub average_win: f64,
    pub average_loss: f64,
    pub largest_win: f64,
    pub largest_loss: f64,
    pub profit_factor: f64,

    // Risk metrics
    pub max_drawdown: f64,
    pub max_drawdown_percentage: f64,
    pub max_drawdown_duration_days: i64,
    pub volatility: f64,

    // Ratio metrics
    pub win_rate: f64,
    pub loss_rate: f64,
    pub expectancy: f64,
    pub sharpe_ratio: Option<f64>,
    pub sortino_ratio: Option<f64>,
    pub calmar_ratio: Option<f64>,
    pub recovery_factor: Option<f64>,

    // Timing metrics
    pub average_holding_period_minutes: f64,
    pub average_time_to_execute_signal: f64,

    // Streak analysis
    pub longest_winning_streak: usize,
    pub longest_losing_streak: usize,
    pub current_streak: i32, // Positive for wins, negative for losses

    // Risk-adjusted returns
    pub return_over_max_drawdown: Option<f64>,
    pub ulcer_index: Option<f64>,
}

/// Strategy performance analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyPerformance {
    pub strategy_name: String,
    pub parameters: HashMap<String, f64>, // Strategy parameters used
    pub metrics: PerformanceMetrics,
    pub trade_records: Vec<TradeRecord>,
    pub signal_records: Vec<SignalRecord>,
    pub daily_performance: Vec<DailyPerformance>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyPerformance {
    pub date: DateTime<Utc>,
    pub pnl: f64,
    pub pnl_percentage: f64,
    pub trades_count: usize,
    pub volume_traded: f64,
    pub market_return: Option<f64>,
    pub strategy_return: f64,
    pub benchmark_return: Option<f64>,
    pub alpha: Option<f64>,
    pub beta: Option<f64>,
}

/// System-wide analytics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemAnalytics {
    pub timestamp: DateTime<Utc>,
    pub uptime_seconds: u64,
    pub total_signals_generated: u64,
    pub total_orders_executed: u64,
    pub total_trades_completed: u64,
    pub active_positions: usize,
    pub total_pnl: f64,
    pub win_rate: f64,
    pub average_pnl_per_trade: f64,
    pub largest_drawdown: f64,
    pub current_drawdown: f64,
    pub system_health_score: f64, // 0-100 score
    pub strategy_performance: HashMap<String, PerformanceMetrics>,
}

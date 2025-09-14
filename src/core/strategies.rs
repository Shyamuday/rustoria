use crate::shared::*;
use async_trait::async_trait;

#[async_trait]
pub trait Strategy {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    async fn analyze(&self, candles: &[CandleData]) -> Result<Vec<TradingSignal>>;
    fn risk_per_trade(&self) -> f64;
}

/// Simple Moving Average Crossover Strategy
pub struct SimpleMAStrategy {
    fast_period: usize,
    slow_period: usize,
    risk_per_trade: f64,
}

impl SimpleMAStrategy {
    pub fn new(fast_period: usize, slow_period: usize) -> Self {
        Self {
            fast_period,
            slow_period,
            risk_per_trade: 0.02, // 2% risk per trade
        }
    }
}

#[async_trait]
impl Strategy for SimpleMAStrategy {
    fn name(&self) -> &str {
        "Simple MA Crossover"
    }

    fn description(&self) -> &str {
        "Moving average crossover strategy using fast and slow MA"
    }

    async fn analyze(&self, candles: &[CandleData]) -> Result<Vec<TradingSignal>> {
        if candles.len() < self.slow_period {
            return Ok(Vec::new());
        }

        let mut signals = Vec::new();

        // Calculate moving averages
        for i in self.slow_period..candles.len() {
            let fast_ma = calculate_ma(&candles[i - self.fast_period + 1..=i], self.fast_period);
            let slow_ma = calculate_ma(&candles[i - self.slow_period + 1..=i], self.slow_period);

            if i > self.slow_period {
                let prev_fast_ma = calculate_ma(&candles[i - self.fast_period..i], self.fast_period);
                let prev_slow_ma = calculate_ma(&candles[i - self.slow_period..i], self.slow_period);

                // Bullish crossover
                if prev_fast_ma <= prev_slow_ma && fast_ma > slow_ma {
                    signals.push(TradingSignal {
                        token: 0, // Will be set by caller
                        symbol: "UNKNOWN".to_string(), // Will be set by caller
                        signal_type: SignalType::Buy,
                        price: candles[i].close,
                        timestamp: candles[i].timestamp,
                        reason: format!("MA Crossover: Fast({}) crossed above Slow({})", self.fast_period, self.slow_period),
                        confidence: 0.7,
                        order_id: None,
                    });
                }
                // Bearish crossover
                else if prev_fast_ma >= prev_slow_ma && fast_ma < slow_ma {
                    signals.push(TradingSignal {
                        token: 0, // Will be set by caller
                        symbol: "UNKNOWN".to_string(), // Will be set by caller
                        signal_type: SignalType::Sell,
                        price: candles[i].close,
                        timestamp: candles[i].timestamp,
                        reason: format!("MA Crossover: Fast({}) crossed below Slow({})", self.fast_period, self.slow_period),
                        confidence: 0.7,
                        order_id: None,
                    });
                }
            }
        }

        Ok(signals)
    }

    fn risk_per_trade(&self) -> f64 {
        self.risk_per_trade
    }
}

/// RSI Strategy
pub struct RSIStrategy {
    period: usize,
    overbought_level: f64,
    oversold_level: f64,
    risk_per_trade: f64,
}

impl RSIStrategy {
    pub fn new(period: usize, overbought: f64, oversold: f64) -> Self {
        Self {
            period,
            overbought_level: overbought,
            oversold_level: oversold,
            risk_per_trade: 0.015, // 1.5% risk per trade
        }
    }
}

#[async_trait]
impl Strategy for RSIStrategy {
    fn name(&self) -> &str {
        "RSI Strategy"
    }

    fn description(&self) -> &str {
        "Relative Strength Index strategy for overbought/oversold signals"
    }

    async fn analyze(&self, candles: &[CandleData]) -> Result<Vec<TradingSignal>> {
        if candles.len() < self.period + 1 {
            return Ok(Vec::new());
        }

        let mut signals = Vec::new();
        let mut rsi_values = Vec::new();

        // Calculate RSI for all candles to see the range
        for i in self.period..candles.len() {
            let rsi = calculate_rsi(&candles[i - self.period..i]);
            rsi_values.push(rsi);
        }

        // Debug: Print RSI range
        if !rsi_values.is_empty() {
            let min_rsi = rsi_values.iter().fold(f64::INFINITY, |a, &b| a.min(b));
            let max_rsi = rsi_values.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b));
            println!("🔍 RSI Debug - Min: {:.2}, Max: {:.2}, Oversold: {:.1}, Overbought: {:.1}",
                min_rsi, max_rsi, self.oversold_level, self.overbought_level);
        }

        for i in self.period..candles.len() {
            let rsi = calculate_rsi(&candles[i - self.period..i]);

            // Oversold signal (buy) - make it more sensitive
            if rsi <= self.oversold_level + 5.0 { // Increased sensitivity
                signals.push(TradingSignal {
                    token: 0,
                    symbol: "UNKNOWN".to_string(),
                    signal_type: SignalType::Buy,
                    price: candles[i].close,
                    timestamp: candles[i].timestamp,
                    reason: format!("RSI Oversold: {:.2} <= {:.1}", rsi, self.oversold_level + 5.0),
                    confidence: (self.oversold_level + 5.0 - rsi) / (self.oversold_level + 5.0),
                    order_id: None,
                });
            }
            // Overbought signal (sell) - make it more sensitive
            else if rsi >= self.overbought_level - 5.0 { // Increased sensitivity
                signals.push(TradingSignal {
                    token: 0,
                    symbol: "UNKNOWN".to_string(),
                    signal_type: SignalType::Sell,
                    price: candles[i].close,
                    timestamp: candles[i].timestamp,
                    reason: format!("RSI Overbought: {:.2} >= {:.1}", rsi, self.overbought_level - 5.0),
                    confidence: (rsi - (self.overbought_level - 5.0)) / (100.0 - (self.overbought_level - 5.0)),
                    order_id: None,
                });
            }
        }

        Ok(signals)
    }

    fn risk_per_trade(&self) -> f64 {
        self.risk_per_trade
    }
}

// Helper functions
fn calculate_ma(candles: &[CandleData], period: usize) -> f64 {
    if candles.len() != period {
        return 0.0;
    }

    let sum: f64 = candles.iter().map(|c| c.close).sum();
    sum / period as f64
}

fn calculate_rsi(candles: &[CandleData]) -> f64 {
    if candles.len() < 14 {
        return 50.0;
    }

    // Calculate initial gains and losses
    let mut gains = Vec::new();
    let mut losses = Vec::new();

    for i in 1..candles.len() {
        let change = candles[i].close - candles[i - 1].close;
        if change > 0.0 {
            gains.push(change);
            losses.push(0.0);
        } else {
            gains.push(0.0);
            losses.push(change.abs());
        }
    }

    // Calculate initial average gain and loss
    let avg_gain = gains.iter().sum::<f64>() / gains.len() as f64;
    let avg_loss = losses.iter().sum::<f64>() / losses.len() as f64;

    if avg_loss == 0.0 {
        return 100.0;
    }

    // Calculate RS and RSI
    let rs = avg_gain / avg_loss;
    100.0 - (100.0 / (1.0 + rs))
}

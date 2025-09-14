use chrono::{DateTime, Utc};
use crate::shared::*;
use crate::infrastructure::*;
use crate::core::*;
// Removed duplicate imports and unused HashMap

#[derive(Debug)]
pub struct BacktestResult {
    pub total_signals: usize,
    pub winning_trades: usize,
    pub losing_trades: usize,
    pub total_pnl: f64,
    pub win_rate: f64,
    pub max_drawdown: f64,
    pub sharpe_ratio: f64,
}

pub struct BacktestEngine {
    storage: DataStorage,
}

impl BacktestEngine {
    pub fn new() -> Self {
        Self {
            storage: DataStorage::new("./data/historical"),
        }
    }

    pub async fn run_backtest(
        &self,
        symbol: &str,
        strategy_name: &str,
    ) -> Result<BacktestResult> {
        println!("📊 Running backtest for {} with {} strategy", symbol, strategy_name);

        // Load historical data
        // Load daily candles for trend analysis
        let candles = if self.storage.daily_data_exists(symbol) {
            // Load daily candles if available
            match self.storage.load_daily_candles(symbol) {
                Ok(daily) => {
                    println!("📊 Using daily candles for trend analysis");
                    daily
                }
                Err(_) => {
                    // Fallback to hourly data if daily not available
                    println!("⚠️  Daily data not found, falling back to hourly data");
                    self.storage.load_candles(symbol)?
                }
            }
        } else {
            // Fallback to hourly data
            println!("⚠️  Daily data not found, falling back to hourly data");
            self.storage.load_candles(symbol)?
        };
        if candles.is_empty() {
            return Err(TradingError::ValidationError {
                message: format!("No data found for symbol: {}", symbol),
                field: "candles".to_string(),
                value: "empty array".to_string(),
                expected_format: "non-empty historical data".to_string(),
            });
        }

        println!("📈 Loaded {} candles for {}", candles.len(), symbol);

        // Create strategy
        let strategy: Box<dyn Strategy> = match strategy_name {
            "ma" => Box::new(SimpleMAStrategy::new(5, 20)),
            "rsi" => Box::new(RSIStrategy::new(14, 70.0, 30.0)),
            _ => {
                return Err(TradingError::StrategyError {
                    message: format!("Unknown strategy: {}", strategy_name),
                    strategy_name: strategy_name.to_string(),
                    input_data_size: 0,
                    suggestion: "Use 'ma' for MA Crossover or 'rsi' for RSI strategy".to_string(),
                });
            }
        };

        // Run strategy analysis
        let signals = strategy.analyze(&candles).await?;
        println!("🎯 Generated {} signals", signals.len());

        if signals.is_empty() {
            return Ok(BacktestResult {
                total_signals: 0,
                winning_trades: 0,
                losing_trades: 0,
                total_pnl: 0.0,
                win_rate: 0.0,
                max_drawdown: 0.0,
                sharpe_ratio: 0.0,
            });
        }

        // Simulate trades
        let trades = self.simulate_trades(&signals, &candles)?;
        let result = self.calculate_metrics(&trades)?;

        println!("📊 Backtest Results:");
        println!("   • Total Signals: {}", result.total_signals);
        println!("   • Win Rate: {:.1}%", result.win_rate * 100.0);
        println!("   • Total P&L: {:.2}", result.total_pnl);
        println!("   • Max Drawdown: {:.2}", result.max_drawdown);
        println!("   • Sharpe Ratio: {:.2}", result.sharpe_ratio);

        Ok(result)
    }

    fn simulate_trades(&self, signals: &[TradingSignal], candles: &[CandleData]) -> Result<Vec<SimulatedTrade>> {
        let mut trades = Vec::new();
        let commission_rate = 0.0001; // 0.01% commission
        let slippage = 0.0002; // 0.02% slippage

        for signal in signals {
            // Find entry candle
            let entry_idx = candles.iter().position(|c| c.timestamp == signal.timestamp);
            if entry_idx.is_none() {
                continue;
            }
            let entry_idx = entry_idx.unwrap();

            // Calculate exit (hold for 24 hours or until end of data)
            let exit_idx = (entry_idx + 24).min(candles.len() - 1);

            if exit_idx <= entry_idx {
                continue;
            }

            let entry_price = match signal.signal_type {
                SignalType::Buy => signal.price * (1.0 + slippage),
                SignalType::Sell => signal.price * (1.0 - slippage),
                SignalType::Hold => continue,
            };

            let exit_price = match signal.signal_type {
                SignalType::Buy => candles[exit_idx].close * (1.0 - slippage),
                SignalType::Sell => candles[exit_idx].close * (1.0 + slippage),
                SignalType::Hold => continue,
            };

            let quantity = 100.0; // Fixed quantity for simulation
            let pnl = match signal.signal_type {
                SignalType::Buy => (exit_price - entry_price) * quantity,
                SignalType::Sell => (entry_price - exit_price) * quantity,
                SignalType::Hold => 0.0,
            };

            let commission = (entry_price * quantity * commission_rate) +
                           (exit_price * quantity * commission_rate);

            trades.push(SimulatedTrade {
                entry_time: signal.timestamp,
                exit_time: candles[exit_idx].timestamp,
                entry_price,
                exit_price,
                quantity,
                pnl: pnl - commission,
                signal_type: signal.signal_type.clone(),
            });
        }

        Ok(trades)
    }

    fn calculate_metrics(&self, trades: &[SimulatedTrade]) -> Result<BacktestResult> {
        if trades.is_empty() {
            return Ok(BacktestResult {
                total_signals: 0,
                winning_trades: 0,
                losing_trades: 0,
                total_pnl: 0.0,
                win_rate: 0.0,
                max_drawdown: 0.0,
                sharpe_ratio: 0.0,
            });
        }

        let winning_trades = trades.iter().filter(|t| t.pnl > 0.0).count();
        let losing_trades = trades.iter().filter(|t| t.pnl < 0.0).count();
        let total_pnl: f64 = trades.iter().map(|t| t.pnl).sum();
        let win_rate = winning_trades as f64 / trades.len() as f64;

        // Calculate drawdown
        let mut peak = 0.0;
        let mut max_drawdown = 0.0;
        let mut current_pnl = 0.0;

        for trade in trades {
            current_pnl += trade.pnl;
            if current_pnl > peak {
                peak = current_pnl;
            }
            let drawdown = peak - current_pnl;
            if drawdown > max_drawdown {
                max_drawdown = drawdown;
            }
        }

        // Simple Sharpe ratio calculation (could be improved)
        let returns: Vec<f64> = trades.iter().map(|t| t.pnl).collect();
        let avg_return = returns.iter().sum::<f64>() / returns.len() as f64;
        let variance = returns.iter()
            .map(|r| (r - avg_return).powi(2))
            .sum::<f64>() / returns.len() as f64;
        let std_dev = variance.sqrt();
        let sharpe_ratio = if std_dev > 0.0 { avg_return / std_dev } else { 0.0 };

        Ok(BacktestResult {
            total_signals: trades.len(),
            winning_trades,
            losing_trades,
            total_pnl,
            win_rate,
            max_drawdown,
            sharpe_ratio,
        })
    }

    pub fn list_available_symbols(&self) -> Result<Vec<String>> {
        self.storage.list_symbols()
    }
}

#[derive(Debug)]
pub struct SimulatedTrade {
    pub entry_time: DateTime<Utc>,
    pub exit_time: DateTime<Utc>,
    pub entry_price: f64,
    pub exit_price: f64,
    pub quantity: f64,
    pub pnl: f64,
    pub signal_type: SignalType,
}

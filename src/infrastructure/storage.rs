use crate::shared::*;
use std::fs;
use std::path::Path;
use chrono::{DateTime, Utc};

#[derive(Debug)]
pub struct DataStorage {
    data_dir: String,
}

impl DataStorage {
    pub fn new(data_dir: &str) -> Self {
        // Create data directory if it doesn't exist
        if !Path::new(data_dir).exists() {
            fs::create_dir_all(data_dir).unwrap_or_else(|e| {
                eprintln!("Warning: Failed to create data directory: {}", e);
            });
        }

        Self {
            data_dir: data_dir.to_string(),
        }
    }

    pub fn save_candles(&self, symbol: &str, candles: &[CandleData]) -> Result<()> {
        let filename = format!("{}/{}_1h_candles.json", self.data_dir, symbol);
        let data = serde_json::to_string_pretty(candles)
            .map_err(|e| TradingError::ApiError {
                message: format!("Failed to serialize candles: {}", e),
                endpoint: None,
                status_code: None,
                retry_after: None,
            })?;

        fs::write(&filename, data)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to save candles: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,
                current_usage: None,
                limit: None,
            })?;

        Ok(())
    }

    pub fn convert_hourly_to_daily(&self, hourly_candles: &[CandleData]) -> Vec<CandleData> {
        use std::collections::HashMap;
        use chrono::Datelike;

        let mut daily_map: HashMap<(i32, u32, u32), Vec<&CandleData>> = HashMap::new();

        // Group hourly candles by date
        for candle in hourly_candles {
            let date = candle.timestamp.date_naive();
            let key = (date.year(), date.month(), date.day());
            daily_map.entry(key).or_insert(Vec::new()).push(candle);
        }

        let mut daily_candles = Vec::new();

        // Convert each day's hourly candles to one daily candle
        for ((_year, _month, _day), day_candles) in daily_map {
            if day_candles.is_empty() {
                continue;
            }

            let open = day_candles.first().unwrap().open;
            let close = day_candles.last().unwrap().close;
            let high = day_candles.iter().map(|c| c.high).fold(f64::NEG_INFINITY, |a, b| a.max(b));
            let low = day_candles.iter().map(|c| c.low).fold(f64::INFINITY, |a, b| a.min(b));
            let volume = day_candles.iter().map(|c| c.volume).sum();

            // Use the timestamp of the first candle of the day
            let mut timestamp = day_candles.first().unwrap().timestamp;
            // Set time to start of day (00:00:00)
            timestamp = timestamp.date_naive().and_hms_opt(0, 0, 0).unwrap().and_utc();

            daily_candles.push(CandleData {
                timestamp,
                open,
                high,
                low,
                close,
                volume,
            });
        }

        // Sort by timestamp
        daily_candles.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));
        daily_candles
    }

    pub fn save_daily_candles(&self, symbol: &str, daily_candles: &[CandleData]) -> Result<()> {
        let filename = format!("{}/{}_daily_candles.json", self.data_dir, symbol);
        let data = serde_json::to_string_pretty(daily_candles)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to serialize daily candles: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,
                current_usage: None,
                limit: None,
            })?;

        fs::write(&filename, data)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to save daily candles: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,
                current_usage: None,
                limit: None,
            })?;

        println!("💾 Saved {} daily candles for {}", daily_candles.len(), symbol);
        Ok(())
    }

    pub fn daily_data_exists(&self, symbol: &str) -> bool {
        let filename = format!("{}/{}_daily_candles.json", self.data_dir, symbol);
        Path::new(&filename).exists()
    }

    pub fn load_daily_candles(&self, symbol: &str) -> Result<Vec<CandleData>> {
        let filename = format!("{}/{}_daily_candles.json", self.data_dir, symbol);

        if !Path::new(&filename).exists() {
            return Ok(Vec::new());
        }

        let data = fs::read_to_string(&filename)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to read daily candles file: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,
                current_usage: None,
                limit: None,
            })?;

        let candles: Vec<CandleData> = serde_json::from_str(&data)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to parse daily candles: {}", e),
                resource_type: crate::shared::error::ResourceType::Memory,
                current_usage: None,
                limit: None,
            })?;

        Ok(candles)
    }

    pub fn load_candles(&self, symbol: &str) -> Result<Vec<CandleData>> {
        let filename = format!("{}/{}_1h_candles.json", self.data_dir, symbol);

        if !Path::new(&filename).exists() {
            return Ok(Vec::new());
        }

        let data = fs::read_to_string(&filename)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to read candles file: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,
                current_usage: None,
                limit: None,
            })?;

        let candles: Vec<CandleData> = serde_json::from_str(&data)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to parse candles: {}", e),
                resource_type: crate::shared::error::ResourceType::Memory,
                current_usage: None,
                limit: None,
            })?;

        Ok(candles)
    }

    pub fn save_signals(&self, signals: &[TradingSignal]) -> Result<()> {
        let filename = format!("{}/signals.json", self.data_dir);
        let data = serde_json::to_string_pretty(signals)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to serialize signals: {}", e),
                resource_type: crate::shared::error::ResourceType::Memory,
                current_usage: None,
                limit: None,
            })?;

        fs::write(&filename, data)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to save signals: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,
                current_usage: None,
                limit: None,
            })?;

        Ok(())
    }

    pub fn load_signals(&self) -> Result<Vec<TradingSignal>> {
        let filename = format!("{}/signals.json", self.data_dir);

        if !Path::new(&filename).exists() {
            return Ok(Vec::new());
        }

        let data = fs::read_to_string(&filename)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to read signals file: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,
                current_usage: None,
                limit: None,
            })?;

        let signals: Vec<TradingSignal> = serde_json::from_str(&data)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to parse signals: {}", e),
                resource_type: crate::shared::error::ResourceType::Memory,
                current_usage: None,
                limit: None,
            })?;

        Ok(signals)
    }

    pub fn save_positions(&self, positions: &[Position]) -> Result<()> {
        let filename = format!("{}/positions.json", self.data_dir);
        let data = serde_json::to_string_pretty(positions)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to serialize positions: {}", e),
                resource_type: crate::shared::error::ResourceType::Memory,
                current_usage: None,
                limit: None,
            })?;

        fs::write(&filename, data)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to save positions: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,
                current_usage: None,
                limit: None,
            })?;

        Ok(())
    }

    pub fn load_positions(&self) -> Result<Vec<Position>> {
        let filename = format!("{}/positions.json", self.data_dir);

        if !Path::new(&filename).exists() {
            return Ok(Vec::new());
        }

        let data = fs::read_to_string(&filename)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to read positions file: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        let positions: Vec<Position> = serde_json::from_str(&data)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to parse positions: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        Ok(positions)
    }

    pub fn list_symbols(&self) -> Result<Vec<String>> {
        let mut symbols = Vec::new();

        if let Ok(entries) = fs::read_dir(&self.data_dir) {
            for entry in entries.flatten() {
                if let Some(filename) = entry.file_name().to_str() {
                    if filename.ends_with("_1h_candles.json") {
                        if let Some(symbol) = filename.strip_suffix("_1h_candles.json") {
                            symbols.push(symbol.to_string());
                        }
                    } else if filename.ends_with("_daily_candles.json") {
                        if let Some(symbol) = filename.strip_suffix("_daily_candles.json") {
                            symbols.push(symbol.to_string());
                        }
                    }
                }
            }
        }

        Ok(symbols)
    }

    // ===== SIGNAL & TRADE STORAGE METHODS =====

    /// Save a signal record (IMPROVEMENT NEEDED: Add async support and batching)
    pub fn save_signal(&self, signal: &SignalRecord) -> Result<()> {
        let filename = format!("{}/signals/{}.json", self.data_dir, signal.id);
        self.ensure_directory_exists("signals")?;

        let data = serde_json::to_string_pretty(signal)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to serialize signal: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        fs::write(&filename, data)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to save signal: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        // Also append to signals log
        self.append_to_signals_log(signal)?;

        Ok(())
    }

    /// Load all signal records
    pub fn load_signal_records(&self) -> Result<Vec<SignalRecord>> {
        let signals_dir = format!("{}/signals", self.data_dir);
        let mut signals = Vec::new();

        if Path::new(&signals_dir).exists() {
            if let Ok(entries) = fs::read_dir(&signals_dir) {
                for entry in entries.flatten() {
                    if let Ok(content) = fs::read_to_string(entry.path()) {
                        if let Ok(signal) = serde_json::from_str::<SignalRecord>(&content) {
                            signals.push(signal);
                        }
                    }
                }
            }
        }

        // Sort by timestamp (newest first)
        signals.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        Ok(signals)
    }

    /// Save a trade record
    pub fn save_trade(&self, trade: &TradeRecord) -> Result<()> {
        let filename = format!("{}/trades/{}.json", self.data_dir, trade.id);
        self.ensure_directory_exists("trades")?;

        let data = serde_json::to_string_pretty(trade)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to serialize trade: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        fs::write(&filename, data)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to save trade: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        // Also append to trades log
        self.append_to_trades_log(trade)?;

        Ok(())
    }

    /// Load all trade records
    pub fn load_trades(&self) -> Result<Vec<TradeRecord>> {
        let trades_dir = format!("{}/trades", self.data_dir);
        let mut trades = Vec::new();

        if Path::new(&trades_dir).exists() {
            if let Ok(entries) = fs::read_dir(&trades_dir) {
                for entry in entries.flatten() {
                    if let Ok(content) = fs::read_to_string(entry.path()) {
                        if let Ok(trade) = serde_json::from_str::<TradeRecord>(&content) {
                            trades.push(trade);
                        }
                    }
                }
            }
        }

        // Sort by entry time (newest first)
        trades.sort_by(|a, b| b.entry_time.cmp(&a.entry_time));
        Ok(trades)
    }

    /// Save performance metrics
    pub fn save_performance(&self, strategy_name: &str, performance: &PerformanceMetrics) -> Result<()> {
        let filename = format!("{}/performance/{}_performance.json", self.data_dir, strategy_name);
        self.ensure_directory_exists("performance")?;

        let data = serde_json::to_string_pretty(performance)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to serialize performance: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        fs::write(&filename, data)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to save performance: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        Ok(())
    }

    /// Load performance metrics
    pub fn load_performance(&self, strategy_name: &str) -> Result<Option<PerformanceMetrics>> {
        let filename = format!("{}/performance/{}_performance.json", self.data_dir, strategy_name);

        if Path::new(&filename).exists() {
            let content = fs::read_to_string(&filename)
                .map_err(|e| TradingError::SystemError {
                    message: format!("Failed to read performance file: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,                })?;

            let performance = serde_json::from_str(&content)
                .map_err(|e| TradingError::SystemError {
                    message: format!("Failed to parse performance: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,                })?;

            Ok(Some(performance))
        } else {
            Ok(None)
        }
    }

    /// Save system analytics
    pub fn save_system_analytics(&self, analytics: &SystemAnalytics) -> Result<()> {
        let filename = format!("{}/system_analytics.json", self.data_dir);

        let data = serde_json::to_string_pretty(analytics)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to serialize system analytics: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        fs::write(&filename, data)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to save system analytics: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        Ok(())
    }

    /// Load system analytics
    pub fn load_system_analytics(&self) -> Result<Option<SystemAnalytics>> {
        let filename = format!("{}/system_analytics.json", self.data_dir);

        if Path::new(&filename).exists() {
            let content = fs::read_to_string(&filename)
                .map_err(|e| TradingError::SystemError {
                    message: format!("Failed to read system analytics: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,                })?;

            let analytics = serde_json::from_str(&content)
                .map_err(|e| TradingError::SystemError {
                    message: format!("Failed to parse system analytics: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,                })?;

            Ok(Some(analytics))
        } else {
            Ok(None)
        }
    }

    /// Get signals by date range
    pub fn get_signals_by_date_range(&self, start_date: DateTime<Utc>, end_date: DateTime<Utc>) -> Result<Vec<SignalRecord>> {
        let all_signals = self.load_signal_records()?;
        let filtered_signals: Vec<SignalRecord> = all_signals
            .into_iter()
            .filter(|signal| signal.timestamp >= start_date && signal.timestamp <= end_date)
            .collect();
        Ok(filtered_signals)
    }

    /// Get trades by date range
    pub fn get_trades_by_date_range(&self, start_date: DateTime<Utc>, end_date: DateTime<Utc>) -> Result<Vec<TradeRecord>> {
        let all_trades = self.load_trades()?;
        let filtered_trades: Vec<TradeRecord> = all_trades
            .into_iter()
            .filter(|trade| trade.entry_time >= start_date && trade.entry_time <= end_date)
            .collect();
        Ok(filtered_trades)
    }

    /// Get signals by token
    pub fn get_signals_by_token(&self, token: u64) -> Result<Vec<SignalRecord>> {
        let all_signals = self.load_signal_records()?;
        let filtered_signals: Vec<SignalRecord> = all_signals
            .into_iter()
            .filter(|signal| signal.token == token)
            .collect();
        Ok(filtered_signals)
    }

    /// Get trades by token
    pub fn get_trades_by_token(&self, token: u64) -> Result<Vec<TradeRecord>> {
        let all_trades = self.load_trades()?;
        let filtered_trades: Vec<TradeRecord> = all_trades
            .into_iter()
            .filter(|trade| trade.token == token)
            .collect();
        Ok(filtered_trades)
    }

    // ===== PRIVATE HELPER METHODS =====

    fn ensure_directory_exists(&self, dirname: &str) -> Result<()> {
        let dir_path = format!("{}/{}", self.data_dir, dirname);
        if !Path::new(&dir_path).exists() {
            fs::create_dir_all(&dir_path)
                .map_err(|e| TradingError::SystemError {
                    message: format!("Failed to create directory {}: {}", dirname, e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,                })?;
        }
        Ok(())
    }

    fn append_to_signals_log(&self, signal: &SignalRecord) -> Result<()> {
        let log_filename = format!("{}/signals_log.jsonl", self.data_dir);
        let log_entry = serde_json::to_string(signal)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to serialize signal for log: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        // Append to log file (JSON Lines format)
        use std::fs::OpenOptions;
        use std::io::Write;

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_filename)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to open signals log: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        writeln!(file, "{}", log_entry)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to write to signals log: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        Ok(())
    }

    fn append_to_trades_log(&self, trade: &TradeRecord) -> Result<()> {
        let log_filename = format!("{}/trades_log.jsonl", self.data_dir);
        let log_entry = serde_json::to_string(trade)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to serialize trade for log: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        // Append to log file (JSON Lines format)
        use std::fs::OpenOptions;
        use std::io::Write;

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_filename)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to open trades log: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        writeln!(file, "{}", log_entry)
            .map_err(|e| TradingError::SystemError {
                message: format!("Failed to write to trades log: {}", e),
                resource_type: crate::shared::error::ResourceType::Disk,                current_usage: None,                limit: None,            })?;

        Ok(())
    }
}

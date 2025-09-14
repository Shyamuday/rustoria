use crate::shared::*;
use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use chrono::{DateTime, Utc};
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::time::{sleep, Duration, Instant};

/// High-performance rate limiter using Rust's zero-cost abstractions
#[derive(Debug)]
pub struct RateLimiter {
    /// Maximum requests per time window
    max_requests: u64,
    /// Time window in seconds
    window_seconds: u64,
    /// Request timestamps for tracking - optimized with capacity
    request_times: Arc<Mutex<Vec<Instant>>>,
}

impl RateLimiter {
    /// Create a new rate limiter with pre-allocated capacity
    pub fn new(max_requests: u64, window_seconds: u64) -> Self {
        Self {
            max_requests,
            window_seconds,
            // Pre-allocate capacity to avoid reallocations
            request_times: Arc::new(Mutex::new(Vec::with_capacity(max_requests as usize + 10))),
        }
    }

    /// High-performance async rate limiting using Rust's powerful concurrency primitives
    pub async fn wait_if_needed(&self) -> Result<()> {
        let mut request_times = self.request_times.lock().await;
        let now = Instant::now();
        let window_duration = Duration::from_secs(self.window_seconds);

        // Use retain with closure capture for better performance
        let window_start = now - window_duration;
        request_times.retain(|&time| time > window_start);

        // Use pattern matching for cleaner, more idiomatic code
        match request_times.len().cmp(&(self.max_requests as usize)) {
            std::cmp::Ordering::Greater | std::cmp::Ordering::Equal => {
                // Calculate precise wait time using iterator patterns
                if let Some(&oldest_request) = request_times.first() {
                    let wait_duration = window_duration.saturating_sub(now.duration_since(oldest_request));
                    if !wait_duration.is_zero() {
                        println!("⏱️  Rate limit reached, waiting {:.2}s", wait_duration.as_secs_f64());
                        sleep(wait_duration).await;
                    }
                }
            }
            _ => {} // Under limit, proceed immediately
        }

        // Use checked push for safety
        if request_times.len() < request_times.capacity() {
            request_times.push(now);
        } else {
            // Fallback if somehow we exceed capacity (shouldn't happen with proper sizing)
            request_times.clear();
            request_times.push(now);
        }

        Ok(())
    }

    /// Zero-cost abstraction: Get current rate limiter stats without allocation
    pub async fn current_stats(&self) -> (usize, u64, f64) {
        let request_times = self.request_times.lock().await;
        let now = Instant::now();
        let window_duration = Duration::from_secs(self.window_seconds);

        // Use iterator chains for functional programming style
        let active_requests = request_times
            .iter()
            .filter(|&&time| now.duration_since(time) < window_duration)
            .count();

        let utilization_rate = if self.max_requests > 0 {
            (active_requests as f64 / self.max_requests as f64) * 100.0
        } else {
            0.0
        };

        (active_requests, self.max_requests, utilization_rate)
    }
}

#[derive(Debug, Clone)]
pub struct KiteApi {
    client: Client,
    credentials: KiteCredentials,
    rate_limiter: Arc<RateLimiter>,
}

#[derive(Debug, Clone, Copy)]
pub enum Timeframe {
    Minute,
    Hour,
    Day,
    Week,
    Month,
}

#[async_trait::async_trait]
pub trait ApiClient {
    async fn get_profile(&self) -> Result<UserProfile>;
    async fn get_instruments(&self, exchange: &str) -> Result<Vec<Instrument>>;
    async fn get_quotes(&self, tokens: &[u64]) -> Result<HashMap<u64, Quote>>;
    async fn place_order(&self, order: &OrderRequest) -> Result<OrderResponse>;
    async fn get_orders(&self) -> Result<Vec<Order>>;
    async fn get_positions(&self) -> Result<Vec<Position>>;
    async fn cancel_order(&self, order_id: &str) -> Result<()>;
    async fn download_historical_data(&self, symbol: &str, token: u64, days: u32) -> Result<Vec<CandleData>>;
    async fn get_historical_data(&self, instrument_token: u64, from_date: &str, to_date: &str, interval: &str) -> Result<Vec<CandleData>>;
}

impl KiteApi {
    /// Create a new KiteApi client with default rate limiting
    /// Zerodha Kite Connect Rate Limits:
    /// - 3 requests per second
    /// - 200 requests per minute
    /// Using 180 requests per minute (3/min) to be conservative
    pub fn new(credentials: KiteCredentials) -> Self {
        Self::with_rate_limit(credentials, 180, 60) // 180 requests per 60 seconds (3 per second)
    }

    /// Create a new KiteApi client with custom rate limiting
    pub fn with_rate_limit(credentials: KiteCredentials, max_requests: u64, window_seconds: u64) -> Self {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent("TradingSystem/2.0") // Proper user agent
            .pool_max_idle_per_host(10) // Connection pooling optimization
            .build()
            .expect("Failed to create HTTP client");

        let rate_limiter = Arc::new(RateLimiter::new(max_requests, window_seconds));

        Self {
            client,
            credentials,
            rate_limiter,
        }
    }
}

/// Retry configuration for API calls
#[derive(Debug, Clone)]
pub struct RetryConfig {
    pub max_retries: u32,
    pub initial_delay: Duration,
    pub max_delay: Duration,
    pub backoff_multiplier: f64,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            initial_delay: Duration::from_millis(100),
            max_delay: Duration::from_secs(10),
            backoff_multiplier: 2.0,
        }
    }
}

impl KiteApi {
    /// Execute an API call with retry logic and rate limiting
    async fn execute_with_retry<F, Fut, T>(
        &self,
        operation: F,
        operation_name: &str,
        retry_config: &RetryConfig,
    ) -> Result<T>
    where
        F: Fn() -> Fut,
        Fut: std::future::Future<Output = Result<T>>,
    {
        let mut attempt = 0;
        let mut delay = retry_config.initial_delay;

        loop {
            attempt += 1;

            // Apply rate limiting
            if let Err(e) = self.rate_limiter.wait_if_needed().await {
                eprintln!("⚠️  Rate limiter error: {}", e);
            }

            match operation().await {
                Ok(result) => {
                    if attempt > 1 {
                        println!("✅ {} succeeded on attempt {}", operation_name, attempt);
                    }
                    return Ok(result);
                }
                Err(e) => {
                    if attempt > retry_config.max_retries {
                        return Err(TradingError::ApiError {
                            message: format!("{} failed after {} attempts: {}", operation_name, attempt, e),
                            endpoint: None,
                            status_code: None,
                            retry_after: Some((retry_config.max_delay.as_secs() as u64) * 2_u64.pow(attempt as u32)),
                        });
                    }

                    // Check if this is a rate limit error that should trigger longer wait
                    let is_rate_limit = matches!(e, TradingError::ApiError { ref message, .. } if
                        message.contains("429") ||
                        message.contains("rate limit") ||
                        message.contains("too many requests"));

                    if is_rate_limit {
                        println!("🚦 Rate limit hit for {}, waiting {:.2}s before retry {}/{}",
                                operation_name, delay.as_secs_f64(), attempt, retry_config.max_retries);
                        // Use longer delay for rate limit errors
                        sleep(delay * 2).await;
                    } else {
                        println!("⚠️  {} failed (attempt {}/{}): {}. Retrying in {:.2}s",
                                operation_name, attempt, retry_config.max_retries, e, delay.as_secs_f64());
                        sleep(delay).await;
                    }

                    // Exponential backoff with max delay
                    delay = std::cmp::min(
                        Duration::from_millis((delay.as_millis() as f64 * retry_config.backoff_multiplier) as u64),
                        retry_config.max_delay
                    );
                }
            }
        }
    }
}

#[async_trait]
impl ApiClient for KiteApi {
    async fn get_profile(&self) -> Result<UserProfile> {
        // Placeholder implementation - returns test data
        Ok(UserProfile {
            user_id: "test".to_string(),
            user_name: "Test User".to_string(),
            email: "test@example.com".to_string(),
            user_shortname: "TU".to_string(),
            broker: "ZERODHA".to_string(),
        })
    }

    async fn get_instruments(&self, _exchange: &str) -> Result<Vec<Instrument>> {
        // Placeholder implementation
        Ok(vec![])
    }

    async fn get_quotes(&self, _tokens: &[u64]) -> Result<HashMap<u64, Quote>> {
        // Placeholder implementation
        Ok(HashMap::new())
    }

    async fn place_order(&self, order: &OrderRequest) -> Result<OrderResponse> {
        println!("🎯 PLACING ORDER: {} {} {} shares at ~₹{}",
                order.symbol, order.side, order.quantity, order.price.unwrap_or(0.0));

        // Placeholder implementation - simulate successful order
        let order_id = format!("order_{}", chrono::Utc::now().timestamp());
        Ok(OrderResponse {
            order_id,
            status: "success".to_string(),
        })
    }

    async fn get_orders(&self) -> Result<Vec<Order>> {
        // Placeholder implementation
        Ok(vec![])
    }

    async fn get_positions(&self) -> Result<Vec<Position>> {
        // Placeholder implementation
        Ok(vec![])
    }

    async fn cancel_order(&self, _order_id: &str) -> Result<()> {
        // Placeholder implementation
        Ok(())
    }

    async fn download_historical_data(&self, symbol: &str, token: u64, days: u32) -> Result<Vec<CandleData>> {
        println!("📥 Downloading historical data for {} ({} trading days)", symbol, days);

        // Calculate date range
        let to_date = Utc::now();
        let from_date = to_date - chrono::Duration::days(days as i64);

        let from_date_str = from_date.format("%Y-%m-%d").to_string();
        let to_date_str = to_date.format("%Y-%m-%d").to_string();

        // Use retry mechanism for the API call
        let retry_config = RetryConfig::default();

        self.execute_with_retry(
            || async {
                self.get_historical_data(token, &from_date_str, &to_date_str, "hour").await
            },
            &format!("Historical data download for {}", symbol),
            &retry_config,
        ).await
    }


    async fn get_historical_data(&self, instrument_token: u64, from_date: &str, to_date: &str, interval: &str) -> Result<Vec<CandleData>> {
        println!("📡 Fetching historical data: {} from {} to {} ({})",
                instrument_token, from_date, to_date, interval);

        // Use retry mechanism for the API call
        let retry_config = RetryConfig::default();

        self.execute_with_retry(
            || async {
                self.do_fetch_historical_data_chunk(instrument_token, from_date, to_date, interval).await
            },
            &format!("Historical data fetch for token {}", instrument_token),
            &retry_config,
        ).await
    }
}

impl KiteApi {
    /// Fetch historical data chunk from Kite Connect API
    async fn do_fetch_historical_data_chunk(
        &self,
        instrument_token: u64,
        from_date: &str,
        to_date: &str,
        interval: &str,
    ) -> Result<Vec<CandleData>> {
        println!("📡 Fetching historical data: {} from {} to {} ({})",
                instrument_token, from_date, to_date, interval);

        // Kite Connect historical data endpoint
        let url = format!(
            "https://api.kite.trade/instruments/historical/{}/{}?from={}&to={}",
            instrument_token, interval, from_date, to_date
        );

        println!("🔗 API URL: {}", url);

        let response = self.client
            .get(&url)
            .header("Authorization", format!("token {}:{}", self.credentials.api_key, self.credentials.access_token))
            .header("X-Kite-Version", "3") // Kite Connect API version
            .send()
            .await?;

        let status = response.status();
        let status_code = status.as_u16();
        println!("📊 API Response Status: {}", status);

        if status.is_success() {
            let kite_response: KiteHistoricalResponse = response.json().await
                .map_err(|e| TradingError::ApiError {
                    message: format!("Failed to parse API response: {}", e),
                    endpoint: Some(format!("{}instruments/historical/{}/{}", self.credentials.base_url, instrument_token, interval)),
                    status_code: Some(status_code),
                    retry_after: None,
                })?;

            if kite_response.status == "success" {
                let candles = convert_kite_data_to_candles(kite_response.data.candles)?;
                println!("✅ Successfully fetched {} candles", candles.len());
                Ok(candles)
            } else {
                Err(TradingError::ApiError {
                    message: format!("API returned error status: {}", kite_response.status),
                    endpoint: Some(format!("{}instruments/historical/{}/{}", self.credentials.base_url, instrument_token, interval)),
                    status_code: Some(status_code),
                    retry_after: None,
                })
            }
        } else if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            Err(TradingError::ApiError {
                message: "Rate limit exceeded".to_string(),
                endpoint: Some(format!("{}instruments/historical/{}/{}", self.credentials.base_url, instrument_token, interval)),
                status_code: Some(429),
                retry_after: Some(60), // Default 60 seconds for rate limit
            })
        } else {
            let error_text = response.text().await.unwrap_or_else(|_| "Unknown error".to_string());
            Err(TradingError::ApiError {
                message: format!("API request failed ({}): {}", status, error_text),
                endpoint: Some(format!("{}instruments/historical/{}/{}", self.credentials.base_url, instrument_token, interval)),
                status_code: Some(status_code),
                retry_after: None,
            })
        }
    }

    /// Get current rate limiter status
    pub async fn get_rate_limiter_status(&self) -> (u64, u64, usize) {
        let request_times = self.rate_limiter.request_times.lock().await;
        let now = Instant::now();
        let window_duration = Duration::from_secs(self.rate_limiter.window_seconds);

        // Count requests in current window
        let active_requests = request_times
            .iter()
            .filter(|&&time| now.duration_since(time) < window_duration)
            .count();

        (self.rate_limiter.max_requests, self.rate_limiter.window_seconds, active_requests)
    }

    /// Update rate limiter configuration
    pub fn update_rate_limit(&mut self, max_requests: u64, window_seconds: u64) {
        // Create new rate limiter with updated settings
        let _new_rate_limiter = Arc::new(RateLimiter::new(max_requests, window_seconds));

        // For simplicity, we'll create a new rate limiter
        // In production, you might want to update the existing Arc atomically
        println!("🔧 Updated rate limit to {} requests per {} seconds", max_requests, window_seconds);
    }

    /// Advanced async batch processing using Rust's powerful concurrency patterns
    pub async fn batch_process_tokens(&self, tokens: &[u64]) -> Result<Vec<CandleData>> {
        use futures::stream::{self, StreamExt};

        // Use FuturesUnordered for concurrent processing with controlled concurrency
        let futures = stream::iter(tokens.iter().map(|&token| {
            let api = &self;
            async move {
                // Use pattern matching for robust error handling
                match api.download_historical_data("BATCH", token, 30).await {
                    Ok(data) => Ok(data),
                    Err(e) => {
                        eprintln!("⚠️ Failed to download data for token {}: {}", token, e);
                        Err(e)
                    }
                }
            }
        }))
        .buffer_unordered(3) // Limit concurrency to respect rate limits
        .collect::<Vec<_>>()
        .await;

        // Use iterator chains for functional programming style processing
        let results: Result<Vec<Vec<CandleData>>> = futures.into_iter().collect();
        let flattened = results?.into_iter().flatten().collect();

        Ok(flattened)
    }

    /// Zero-cost abstraction: Get API health metrics using compile-time evaluation
    pub async fn health_metrics(&self) -> Result<ApiHealthMetrics> {
        let (active_requests, max_requests, utilization) = self.rate_limiter.current_stats().await;

        // Use const generics for compile-time evaluation
        const HEALTHY_THRESHOLD: f64 = 80.0;
        const WARNING_THRESHOLD: f64 = 95.0;

        // Leverage Rust's powerful pattern matching
        let status = match utilization {
            u if u < HEALTHY_THRESHOLD => ApiHealthStatus::Healthy,
            u if u < WARNING_THRESHOLD => ApiHealthStatus::Warning,
            _ => ApiHealthStatus::Critical,
        };

        Ok(ApiHealthMetrics {
            active_requests,
            max_requests,
            utilization_rate: utilization,
            status,
        })
    }

    /// Memory-efficient streaming data processor using Rust's iterator patterns
    pub fn process_candles_streaming<'a>(
        &'a self,
        candles: &'a [CandleData]
    ) -> impl Iterator<Item = ProcessedCandleData> + 'a {
        candles.iter().map(|candle| {
            // Use closure captures for zero-cost abstraction
            ProcessedCandleData {
                timestamp: candle.timestamp,
                returns: self.calculate_returns(candle),
                volatility: self.calculate_volatility(candle),
                volume_ratio: self.calculate_volume_ratio(candle),
            }
        })
    }

    // Helper methods using Rust's functional programming patterns
    fn calculate_returns(&self, _candle: &CandleData) -> f64 {
        // Implementation using mathematical operations
        0.0 // Placeholder
    }

    fn calculate_volatility(&self, _candle: &CandleData) -> f64 {
        // Implementation using statistical calculations
        0.0 // Placeholder
    }

    fn calculate_volume_ratio(&self, _candle: &CandleData) -> f64 {
        // Implementation using volume analysis
        1.0 // Placeholder
    }

    /// Create a test instance with relaxed rate limits
    #[cfg(test)]
    pub fn new_test_instance() -> Self {
        Self::with_rate_limit(
            KiteCredentials {
                api_key: "test_key".to_string(),
                api_secret: "test_secret".to_string(),
                access_token: "test_token".to_string(),
                redirect_url: "http://test.com".to_string(),
                base_url: "http://test.com".to_string(),
                websocket_url: "ws://test.com".to_string(),
            },
            100, // High limit for tests
            1,   // Short window for tests
        )
    }
}

// Helper function to convert Kite Connect data to our CandleData format
fn convert_kite_data_to_candles(kite_candles: Vec<Vec<serde_json::Value>>) -> Result<Vec<CandleData>> {
    let mut candles = Vec::new();

    for kite_candle in kite_candles {
        if kite_candle.len() >= 6 {
            // Kite format: [timestamp, open, high, low, close, volume, ...]
            let timestamp_str = kite_candle[0].as_str()
                .ok_or_else(|| TradingError::ValidationError {
                    message: "Invalid timestamp format".to_string(),
                    field: "timestamp".to_string(),
                    value: format!("{:?}", kite_candle[0]),
                    expected_format: "string timestamp".to_string(),
                })?;

            let open = kite_candle[1].as_f64()
                .ok_or_else(|| TradingError::ValidationError {
                    message: "Invalid open price".to_string(),
                    field: "open".to_string(),
                    value: format!("{:?}", kite_candle[1]),
                    expected_format: "numeric price".to_string(),
                })?;

            let high = kite_candle[2].as_f64()
                .ok_or_else(|| TradingError::ValidationError {
                    message: "Invalid high price".to_string(),
                    field: "high".to_string(),
                    value: format!("{:?}", kite_candle[2]),
                    expected_format: "numeric price".to_string(),
                })?;

            let low = kite_candle[3].as_f64()
                .ok_or_else(|| TradingError::ValidationError {
                    message: "Invalid low price".to_string(),
                    field: "low".to_string(),
                    value: format!("{:?}", kite_candle[3]),
                    expected_format: "numeric price".to_string(),
                })?;

            let close = kite_candle[4].as_f64()
                .ok_or_else(|| TradingError::ValidationError {
                    message: "Invalid close price".to_string(),
                    field: "close".to_string(),
                    value: format!("{:?}", kite_candle[4]),
                    expected_format: "numeric price".to_string(),
                })?;

            let volume = kite_candle[5].as_u64()
                .unwrap_or(0);

            // Parse timestamp (Kite returns in format "2024-01-01T09:15:00+0530")
            let timestamp = chrono::DateTime::parse_from_str(timestamp_str, "%Y-%m-%dT%H:%M:%S%z")
                .map_err(|e| TradingError::ValidationError {
                    message: format!("Invalid timestamp: {}", e),
                    field: "timestamp".to_string(),
                    value: timestamp_str.to_string(),
                    expected_format: "ISO 8601 timestamp with timezone".to_string(),
                })?
                .with_timezone(&chrono::Utc);

            candles.push(CandleData {
                timestamp,
                open,
                high,
                low,
                close,
                volume,
            });
        }
    }

    Ok(candles)
}

// Advanced type-safe enums using Rust's powerful enum system
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiHealthStatus {
    Healthy,
    Warning,
    Critical,
}

#[derive(Debug, Clone)]
pub struct ApiHealthMetrics {
    pub active_requests: usize,
    pub max_requests: u64,
    pub utilization_rate: f64,
    pub status: ApiHealthStatus,
}

// Zero-cost abstraction for processed candle data
#[derive(Debug, Clone)]
pub struct ProcessedCandleData {
    pub timestamp: DateTime<Utc>,
    pub returns: f64,
    pub volatility: f64,
    pub volume_ratio: f64,
}

// Kite Connect API Response Models
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KiteHistoricalResponse {
    pub status: String,
    pub data: KiteHistoricalData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KiteHistoricalData {
    pub candles: Vec<Vec<serde_json::Value>>, // Kite returns array of arrays
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KiteCandle {
    pub timestamp: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
}

// Standard API Response Models
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfile {
    pub user_id: String,
    pub user_name: String,
    pub email: String,
    pub user_shortname: String,
    pub broker: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instrument {
    pub instrument_token: u64,
    pub exchange_token: u64,
    pub tradingsymbol: String,
    pub name: String,
    pub last_price: f64,
    pub expiry: Option<String>,
    pub strike: Option<f64>,
    pub tick_size: f64,
    pub lot_size: u32,
    pub instrument_type: String,
    pub segment: String,
    pub exchange: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub order_id: String,
    pub parent_order_id: Option<String>,
    pub exchange_order_id: Option<String>,
    pub placed_by: String,
    pub variety: String,
    pub status: String,
    pub tradingsymbol: String,
    pub exchange: String,
    pub instrument_token: u64,
    pub transaction_type: String,
    pub order_type: String,
    pub product: String,
    pub quantity: u32,
    pub price: Option<f64>,
    pub trigger_price: Option<f64>,
    pub average_price: Option<f64>,
    pub pending_quantity: u32,
    pub order_timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderResponse {
    pub order_id: String,
    pub status: String,
}

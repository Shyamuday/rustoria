use chrono::{Utc, Timelike};
use crate::shared::error::{TradingError, Result};

/// Check if current time is within trading hours (9:15 AM to 3:30 PM IST)
pub fn is_trading_hours() -> bool {
    let now = Utc::now();
    let hour = now.hour();
    let minute = now.minute();

    // Convert to IST (UTC+5:30)
    let ist_hour = (hour + 5) % 24;
    let ist_minute = minute + 30;
    let ist_hour = if ist_minute >= 60 { ist_hour + 1 } else { ist_hour };
    let ist_minute = ist_minute % 60;

    // Trading hours: 9:15 AM to 3:30 PM IST
    match ist_hour {
        9 => ist_minute >= 15,
        10..=14 => true,
        15 => ist_minute <= 30,
        _ => false,
    }
}

/// Load credentials from JSON file
pub fn load_credentials(path: &str) -> Result<crate::shared::models::KiteCredentials> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| TradingError::ConfigError {
            message: format!("Failed to read credentials file: {}", e),
            config_key: "credentials_file".to_string(),
            provided_value: Some(path.to_string()),
            expected_type: "valid JSON file".to_string(),
        })?;

    serde_json::from_str(&content)
        .map_err(|e| TradingError::ConfigError {
            message: format!("Failed to parse credentials: {}", e),
            config_key: "credentials_json".to_string(),
            provided_value: Some(content),
            expected_type: "valid KiteCredentials JSON".to_string(),
        })
}

/// Load credentials with automatic authentication if needed
pub async fn load_credentials_with_auth(path: &str) -> Result<crate::shared::models::KiteCredentials> {
    use crate::infrastructure::AuthManager;

    let mut auth_manager = AuthManager::new(path);
    auth_manager.ensure_valid_session().await
}

/// Check if credentials need refresh based on expiry and market conditions
pub fn should_refresh_credentials(credentials: &crate::shared::models::KiteCredentials) -> bool {
    use chrono::{Utc, Duration};

    // Check token expiry
    if let Some(expiry) = credentials.token_expiry {
        let now = Utc::now();
        let time_until_expiry = expiry.signed_duration_since(now);

        // Refresh if token expires within 1 hour
        if time_until_expiry <= Duration::hours(1) {
            return true;
        }
    }

    // If no expiry set, refresh to be safe
    credentials.token_expiry.is_none()
}

/// Load tradable tokens from JSON file
pub fn load_tokens(path: &str) -> Result<Vec<crate::shared::models::TradableToken>> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| TradingError::ConfigError {
            message: format!("Failed to read tokens file: {}", e),
            config_key: "tokens_file".to_string(),
            provided_value: Some(path.to_string()),
            expected_type: "readable JSON file".to_string(),
        })?;

    serde_json::from_str(&content)
        .map_err(|e| TradingError::ConfigError {
            message: format!("Failed to parse tokens: {}", e),
            config_key: "tokens_json".to_string(),
            provided_value: Some(content),
            expected_type: "valid TradableToken array JSON".to_string(),
        })
}

/// Create HTTP client with proper configuration
pub fn create_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .expect("Failed to create HTTP client")
}

/// Format currency values
pub fn format_currency(value: f64) -> String {
    format!("₹{:.2}", value)
}

/// Format percentage values
pub fn format_percentage(value: f64) -> String {
    format!("{:.2}%", value * 100.0)
}

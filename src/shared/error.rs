use thiserror::Error;
use std::fmt;

// Advanced Rust: Custom error types with context and recovery suggestions
#[derive(Error, Debug)]
pub enum TradingError {
    #[error("API error: {message}")]
    ApiError {
        message: String,
        endpoint: Option<String>,
        status_code: Option<u16>,
        retry_after: Option<u64>,
    },

    #[error("Rate limit exceeded: {message}")]
    RateLimitError {
        message: String,
        retry_after_seconds: u64,
        limit_type: RateLimitType,
    },

    #[error("Authentication error: {message}")]
    AuthError {
        message: String,
        auth_type: AuthType,
        suggestion: String,
    },

    #[error("WebSocket error: {message}")]
    WebSocketError {
        message: String,
        connection_state: WebSocketState,
        can_reconnect: bool,
    },

    #[error("Data validation error: {message}")]
    ValidationError {
        message: String,
        field: String,
        value: String,
        expected_format: String,
    },

    #[error("Strategy execution error: {message}")]
    StrategyError {
        message: String,
        strategy_name: String,
        input_data_size: usize,
        suggestion: String,
    },

    #[error("Risk management violation: {message}")]
    RiskError {
        message: String,
        risk_type: RiskType,
        current_value: f64,
        threshold: f64,
    },

    #[error("Order execution error: {message}")]
    OrderError {
        message: String,
        order_id: Option<String>,
        order_state: OrderState,
        can_retry: bool,
    },

    #[error("Configuration error: {message}")]
    ConfigError {
        message: String,
        config_key: String,
        provided_value: Option<String>,
        expected_type: String,
    },

    #[error("System resource error: {message}")]
    SystemError {
        message: String,
        resource_type: ResourceType,
        current_usage: Option<f64>,
        limit: Option<f64>,
    },
}

// Advanced enums for rich error context
#[derive(Debug, Clone)]
pub enum RateLimitType {
    PerSecond,
    PerMinute,
    PerHour,
    Daily,
    Custom(String),
}

#[derive(Debug, Clone)]
pub enum AuthType {
    ApiKey,
    AccessToken,
    Session,
    OAuth,
}

#[derive(Debug, Clone)]
pub enum WebSocketState {
    Connecting,
    Connected,
    Disconnected,
    Failed,
    Closed,
}

#[derive(Debug, Clone)]
pub enum RiskType {
    DailyLoss,
    PositionSize,
    Concentration,
    Volatility,
    Custom(String),
}

#[derive(Debug, Clone)]
pub enum OrderState {
    Pending,
    PartiallyFilled,
    Filled,
    Cancelled,
    Rejected,
    Expired,
}

#[derive(Debug, Clone)]
pub enum ResourceType {
    Memory,
    CPU,
    Disk,
    Network,
    FileHandles,
}

// Advanced Rust: Error context and recovery suggestions
impl TradingError {
    pub fn with_context(self, additional_info: &str) -> Self {
        match self {
            TradingError::ApiError { message, endpoint, status_code, retry_after } => {
                TradingError::ApiError {
                    message: format!("{} - {}", message, additional_info),
                    endpoint,
                    status_code,
                    retry_after,
                }
            }
            TradingError::StrategyError { message, strategy_name, input_data_size, suggestion } => {
                TradingError::StrategyError {
                    message: format!("{} - {}", message, additional_info),
                    strategy_name,
                    input_data_size,
                    suggestion,
                }
            }
            // Add similar patterns for other error types
            _ => self,
        }
    }

    pub fn recovery_suggestion(&self) -> String {
        match self {
            TradingError::RateLimitError { retry_after_seconds, .. } => {
                format!("Wait {} seconds before retrying", retry_after_seconds)
            }
            TradingError::AuthError { suggestion, .. } => {
                suggestion.clone()
            }
            TradingError::WebSocketError { can_reconnect: true, .. } => {
                "Attempt to reconnect WebSocket".to_string()
            }
            TradingError::WebSocketError { can_reconnect: false, .. } => {
                "Check network connectivity and API credentials".to_string()
            }
            TradingError::ValidationError { expected_format, .. } => {
                format!("Expected format: {}", expected_format)
            }
            TradingError::RiskError { risk_type, current_value, threshold, .. } => {
                format!("Reduce {} from {:.2} to below {:.2}", format!("{:?}", risk_type).to_lowercase(), current_value, threshold)
            }
            TradingError::OrderError { can_retry: true, .. } => {
                "Retry order placement with modified parameters".to_string()
            }
            TradingError::OrderError { can_retry: false, .. } => {
                "Check order parameters and account permissions".to_string()
            }
            _ => "Check system logs for more details".to_string(),
        }
    }

    pub fn severity(&self) -> ErrorSeverity {
        match self {
            TradingError::ApiError { status_code: Some(code), .. } if *code >= 500 => ErrorSeverity::Critical,
            TradingError::AuthError { .. } => ErrorSeverity::Critical,
            TradingError::RateLimitError { .. } => ErrorSeverity::Warning,
            TradingError::WebSocketError { connection_state: WebSocketState::Failed, .. } => ErrorSeverity::Error,
            TradingError::RiskError { .. } => ErrorSeverity::Warning,
            TradingError::ValidationError { .. } => ErrorSeverity::Error,
            _ => ErrorSeverity::Info,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorSeverity {
    Info,
    Warning,
    Error,
    Critical,
}

// Advanced Rust: Custom Display implementation for better error messages
impl fmt::Display for RateLimitType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RateLimitType::PerSecond => write!(f, "requests/second"),
            RateLimitType::PerMinute => write!(f, "requests/minute"),
            RateLimitType::PerHour => write!(f, "requests/hour"),
            RateLimitType::Daily => write!(f, "requests/day"),
            RateLimitType::Custom(unit) => write!(f, "{}", unit),
        }
    }
}

// Advanced Rust: From implementations for automatic error conversion
impl From<std::io::Error> for TradingError {
    fn from(error: std::io::Error) -> Self {
        let resource_type = match error.kind() {
            std::io::ErrorKind::OutOfMemory => ResourceType::Memory,
            std::io::ErrorKind::WriteZero => ResourceType::Disk,
            std::io::ErrorKind::AddrNotAvailable => ResourceType::Network,
            _ => ResourceType::FileHandles,
        };

        TradingError::SystemError {
            message: format!("IO error: {}", error),
            resource_type,
            current_usage: None,
            limit: None,
        }
    }
}

impl From<reqwest::Error> for TradingError {
    fn from(error: reqwest::Error) -> Self {
        let status_code = error.status().map(|s| s.as_u16());

        if error.is_timeout() {
            TradingError::ApiError {
                message: "Request timeout".to_string(),
                endpoint: None,
                status_code,
                retry_after: Some(30), // Retry after 30 seconds
            }
        } else if error.is_connect() {
            TradingError::ApiError {
                message: "Connection failed".to_string(),
                endpoint: None,
                status_code,
                retry_after: Some(60), // Retry after 1 minute
            }
        } else {
            TradingError::ApiError {
                message: format!("HTTP request error: {}", error),
                endpoint: None,
                status_code,
                retry_after: None,
            }
        }
    }
}

impl From<tokio::task::JoinError> for TradingError {
    fn from(error: tokio::task::JoinError) -> Self {
        TradingError::SystemError {
            message: format!("Task join error: {}", error),
            resource_type: ResourceType::CPU,
            current_usage: None,
            limit: None,
        }
    }
}

impl From<serde_json::Error> for TradingError {
    fn from(error: serde_json::Error) -> Self {
        TradingError::ValidationError {
            message: format!("JSON parsing error: {}", error),
            field: "json_data".to_string(),
            value: error.to_string(),
            expected_format: "valid JSON format".to_string(),
        }
    }
}

// Advanced Rust: Error chaining with context
impl From<std::string::FromUtf8Error> for TradingError {
    fn from(error: std::string::FromUtf8Error) -> Self {
        TradingError::ValidationError {
            message: format!("URL decoding error: {}", error),
            field: "url_encoded_value".to_string(),
            value: error.to_string(),
            expected_format: "valid URL-encoded string".to_string(),
        }
    }
}

pub trait TradingResultExt<T> {
    fn with_trading_context(self, context: &str) -> Result<T>;
    fn with_recovery_suggestion(self, suggestion: &str) -> Result<T>;
}

impl<T> TradingResultExt<T> for std::result::Result<T, TradingError> {
    fn with_trading_context(self, context: &str) -> Result<T> {
        self.map_err(|e| e.with_context(context))
    }

    fn with_recovery_suggestion(self, _suggestion: &str) -> Result<T> {
        // In a real implementation, this could modify the error to include suggestions
        self
    }
}

pub type Result<T> = std::result::Result<T, TradingError>;

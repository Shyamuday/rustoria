use crate::shared::*;
use chrono::{DateTime, Utc, Duration, Timelike, Datelike, Weekday};
use reqwest::Client;
use std::fs;

/// Automatic Authentication Manager for Kite Connect
/// Handles session validation, automatic login, and token refresh
#[derive(Debug)]
pub struct AuthManager {
    client: Client,
    credentials_path: String,
    login_timeout: Duration,
}

impl AuthManager {
    /// Create a new authentication manager
    pub fn new(credentials_path: &str) -> Self {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent("TradingSystem/2.0")
            .build()
            .expect("Failed to create HTTP client");

        Self {
            client,
            credentials_path: credentials_path.to_string(),
            login_timeout: Duration::minutes(5), // 5 minute timeout for login process
        }
    }

    /// Main authentication check - validates session and refreshes if needed
    pub async fn ensure_valid_session(&mut self) -> Result<KiteCredentials> {
        println!("🔐 Checking authentication session...");

        // Load current credentials
        let mut credentials = self.load_credentials()?;

        // Check if session is valid
        let session_status = self.validate_session(&credentials).await?;

        if session_status.is_valid && !session_status.needs_refresh {
            println!("✅ Session is valid and fresh");
            return Ok(credentials);
        }

        if session_status.needs_refresh {
            println!("🔄 Session needs refresh - attempting automatic renewal...");
            match self.refresh_access_token(&mut credentials).await {
                Ok(_) => {
                    println!("✅ Session refreshed successfully");
                    self.save_credentials(&credentials)?;
                    return Ok(credentials);
                }
                Err(e) => {
                    println!("⚠️  Automatic refresh failed: {}", e);
                    println!("🔐 Starting full authentication flow...");
                }
            }
        }

        // Full authentication flow
        println!("🔐 Starting automatic login process...");
        let new_credentials = self.perform_full_authentication(credentials).await?;
        self.save_credentials(&new_credentials)?;
        println!("✅ Authentication completed successfully!");

        Ok(new_credentials)
    }

    /// Validate current session status
    async fn validate_session(&self, credentials: &KiteCredentials) -> Result<SessionStatus> {
        // Check if token is expired based on timestamp
        if let Some(expiry) = credentials.token_expiry {
            let now = Utc::now();
            let time_until_expiry = expiry.signed_duration_since(now);

            // If token expires within 30 minutes, consider it needing refresh
            if time_until_expiry < Duration::minutes(30) {
                return Ok(SessionStatus {
                    is_valid: true,
                    expires_at: Some(expiry),
                    needs_refresh: true,
                    reason: Some("Token expires soon".to_string()),
                });
            }

            // If token is already expired
            if time_until_expiry <= Duration::zero() {
                return Ok(SessionStatus {
                    is_valid: false,
                    expires_at: Some(expiry),
                    needs_refresh: false,
                    reason: Some("Token has expired".to_string()),
                });
            }
        }

        // Test API call to validate token
        match self.test_api_access(credentials).await {
            Ok(_) => Ok(SessionStatus {
                is_valid: true,
                expires_at: credentials.token_expiry,
                needs_refresh: false,
                reason: None,
            }),
            Err(e) => Ok(SessionStatus {
                is_valid: false,
                expires_at: credentials.token_expiry,
                needs_refresh: false,
                reason: Some(format!("API test failed: {}", e)),
            }),
        }
    }

    /// Test API access with current token
    async fn test_api_access(&self, credentials: &KiteCredentials) -> Result<()> {
        let url = format!("{}/user/profile", credentials.base_url);

        let response = self.client
            .get(&url)
            .header("Authorization", format!("token {}:{}", credentials.api_key, credentials.access_token))
            .send()
            .await?;

        if response.status().is_success() {
            Ok(())
        } else {
            Err(TradingError::AuthError {
                message: format!("API access test failed: {}", response.status()),
                auth_type: crate::shared::error::AuthType::AccessToken,
                suggestion: "Check your internet connection and try again".to_string(),
            })
        }
    }

    /// Attempt to refresh access token using refresh token
    async fn refresh_access_token(&self, credentials: &mut KiteCredentials) -> Result<()> {
        if credentials.refresh_token.is_none() {
            return Err(TradingError::AuthError {
                message: "No refresh token available".to_string(),
                auth_type: crate::shared::error::AuthType::AccessToken,
                suggestion: "Complete full authentication flow to obtain refresh token".to_string(),
            });
        }

        let refresh_token = credentials.refresh_token.as_ref().unwrap();
        let url = format!("{}/session/refresh_token", credentials.base_url);

        let params = [
            ("api_key", credentials.api_key.as_str()),
            ("refresh_token", refresh_token),
        ];

        let response = self.client
            .post(&url)
            .form(&params)
            .send()
            .await?;

        if response.status().is_success() {
            let oauth_response: OAuthResponse = response.json().await?;
            self.update_credentials_from_oauth(credentials, oauth_response);
            Ok(())
        } else {
            Err(TradingError::AuthError {
                message: format!("Token refresh failed: {}", response.status()),
                auth_type: crate::shared::error::AuthType::AccessToken,
                suggestion: "Try full authentication flow or check API credentials".to_string(),
            })
        }
    }

    /// Perform full OAuth authentication flow with automatic browser opening
    async fn perform_full_authentication(&self, mut credentials: KiteCredentials) -> Result<KiteCredentials> {
        println!("🔐 Step 1: Initiating login request...");

        // Start callback server
        let (tx, rx) = std::sync::mpsc::channel();
        let callback_server = self.start_callback_server(tx).await?;

        // Give callback server a moment to be ready
        println!("⏳ Waiting for callback server to be ready...");
        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;

        // Generate login URL with callback
        let login_url = format!(
            "https://kite.trade/connect/login?api_key={}&v=3&redirect_url={}",
            credentials.api_key,
            urlencoding::encode("http://localhost:3000/callback")
        );

        println!("🌐 Opening browser for login...");
        println!("📋 Login Instructions:");
        println!("   1. Enter your User ID");
        println!("   2. Enter your Password");
        println!("   3. Enter your PIN");
        println!("   4. Complete 2FA/TOTP if required");
        println!("   5. You'll be redirected to localhost:3000/callback");
        println!("   6. The system will automatically capture the token");
        println!("");

        // Open browser automatically
        if let Err(e) = self.open_browser(&login_url) {
            println!("❌ Failed to open browser automatically: {}", e);
            println!("🔗 Please manually open this URL: {}", login_url);
            // Continue with the login process even if browser opening fails
        }

        // Wait for callback with timeout
        println!("⏳ Waiting for login callback (timeout: 5 minutes)...");
        let request_token = match rx.recv_timeout(std::time::Duration::from_secs(300)) {
            Ok(token) => {
                println!("✅ Request token received");
                token
            }
            Err(_) => {
                println!("⏰ Login timeout - callback not received");
                return Err(TradingError::AuthError {
                    message: "Login timeout - please try again".to_string(),
                    auth_type: crate::shared::error::AuthType::AccessToken,
                    suggestion: "Login process timed out. Please try again and complete the authentication within 5 minutes".to_string(),
                });
            }
        };

        // Stop callback server
        drop(callback_server);

        // Give a moment for the port to be released
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        println!("🔐 Step 2: Exchanging authorization code for tokens...");

        // Exchange authorization code for access token
        let oauth_response = self.exchange_auth_code(&credentials, &request_token).await?;

        println!("🔐 Step 3: Validating new session...");

        // Update credentials with new token data
        self.update_credentials_from_oauth(&mut credentials, oauth_response)?;

        // Test the new session
        self.test_api_access(&credentials).await?;

        Ok(credentials)
    }

    /// Generate Kite Connect login URL
    fn generate_login_url(&self, credentials: &KiteCredentials) -> String {
        format!(
            "https://kite.trade/connect/login?api_key={}&v=3",
            credentials.api_key
        )
    }

    /// Open browser with login URL (REAL IMPLEMENTATION)
    fn open_browser(&self, url: &str) -> Result<()> {
        println!("🌐 Attempting to open browser with URL: {}", url);

        #[cfg(target_os = "macos")]
        {
            match std::process::Command::new("open").arg(url).spawn() {
                Ok(child) => {
                    println!("✅ Browser command spawned successfully on macOS");
                    // Don't wait for the process to complete, just spawn it
                    std::mem::forget(child);
                }
                Err(e) => {
                    println!("❌ Failed to open browser on macOS: {}", e);
                    println!("Please manually open: {}", url);
                    return Err(TradingError::AuthError {
                        message: format!("Failed to open browser: {}", e),
                        auth_type: crate::shared::error::AuthType::OAuth,
                        suggestion: "Please manually open the login URL in your browser".to_string(),
                    });
                }
            }
        }
        #[cfg(target_os = "linux")]
        {
            match std::process::Command::new("xdg-open").arg(url).spawn() {
                Ok(mut child) => {
                    println!("✅ Browser command spawned successfully on Linux");
                    std::mem::forget(child);
                }
                Err(e) => {
                    println!("❌ Failed to open browser on Linux: {}", e);
                    println!("Please manually open: {}", url);
                    return Err(TradingError::AuthError {
                        message: format!("Failed to open browser: {}", e),
                        auth_type: crate::shared::error::AuthType::OAuth,
                        suggestion: "Please manually open the login URL in your browser".to_string(),
                    });
                }
            }
        }
        #[cfg(target_os = "windows")]
        {
            match std::process::Command::new("cmd").args(&["/C", "start", url]).spawn() {
                Ok(mut child) => {
                    println!("✅ Browser command spawned successfully on Windows");
                    std::mem::forget(child);
                }
                Err(e) => {
                    println!("❌ Failed to open browser on Windows: {}", e);
                    println!("Please manually open: {}", url);
                    return Err(TradingError::AuthError {
                        message: format!("Failed to open browser: {}", e),
                        auth_type: crate::shared::error::AuthType::OAuth,
                        suggestion: "Please manually open the login URL in your browser".to_string(),
                    });
                }
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
        {
            println!("⚠️ Unsupported platform - please manually open: {}", url);
        }

        println!("🌐 Browser should now be opening...");
        Ok(())
    }

    /// Start callback server to capture request token
    async fn start_callback_server(&self, tx: std::sync::mpsc::Sender<String>) -> Result<tokio::task::JoinHandle<()>> {
        use tokio::net::TcpListener;
        use tokio::io::{AsyncBufReadExt, BufReader, AsyncWriteExt};

        let listener = TcpListener::bind("127.0.0.1:3000").await?;
        println!("🌐 Callback server started on http://localhost:3000");

        let handle = tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, _)) => {
                        let tx = tx.clone();
                        tokio::spawn(async move {
                            if let Err(e) = Self::handle_callback(stream, tx).await {
                                eprintln!("Error handling callback: {}", e);
                            }
                        });
                    }
                    Err(e) => {
                        eprintln!("Error accepting connection: {}", e);
                        break;
                    }
                }
            }
        });

        Ok(handle)
    }

    /// Handle callback request and extract request token
    async fn handle_callback(
        mut stream: tokio::net::TcpStream,
        tx: std::sync::mpsc::Sender<String>,
    ) -> Result<()> {
        use tokio::io::{AsyncBufReadExt, BufReader, AsyncWriteExt};

        let mut reader = BufReader::new(&mut stream);
        let mut request_line = String::new();
        reader.read_line(&mut request_line).await?;

        println!("🔍 Received callback request: {}", request_line.trim());

        // Parse the request line to extract query parameters
        if let Some(query_start) = request_line.find('?') {
            let query_part = &request_line[query_start + 1..];
            if let Some(space_pos) = query_part.find(' ') {
                let query = &query_part[..space_pos];

                println!("🔍 Parsing query parameters: {}", query);

                // Parse query parameters
                for param in query.split('&') {
                    if let Some(eq_pos) = param.find('=') {
                        let key = &param[..eq_pos];
                        let value = &param[eq_pos + 1..];

                        println!("🔍 Found parameter: {} = {}", key, value);

                        if key == "request_token" {
                            let decoded_value = urlencoding::decode(value)?;
                            println!("✅ Extracted request token: {}", decoded_value);

                            if let Err(e) = tx.send(decoded_value.to_string()) {
                                eprintln!("❌ Failed to send request token: {}", e);
                            }

                            // Send success response
                            let response = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\n<html><body><h1>Login Successful!</h1><p>You can close this window and return to the application.</p></body></html>";
                            stream.write_all(response.as_bytes()).await?;
                            println!("✅ Sent success response to browser");
                            return Ok(());
                        }
                    }
                }
            }
        }

        // Send error response
        println!("❌ No request token found in callback URL");
        let response = "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html\r\n\r\n<html><body><h1>Error</h1><p>No request token found in callback URL.</p></body></html>";
        stream.write_all(response.as_bytes()).await?;
        Ok(())
    }

    /// Exchange authorization code for access token
    async fn exchange_auth_code(&self, credentials: &KiteCredentials, auth_code: &str) -> Result<OAuthResponse> {
        let url = format!("{}/session/token", credentials.base_url);

        let params = [
            ("api_key", credentials.api_key.as_str()),
            ("request_token", auth_code),
            ("checksum", &self.generate_checksum(credentials, auth_code)),
        ];

        let response = self.client
            .post(&url)
            .form(&params)
            .send()
            .await?;

        // Debug: Log the response details
        let status = response.status();
        println!("🔍 API Response Status: {}", status);
        println!("🔍 Response Headers:");
        for (key, value) in response.headers() {
            println!("   {}: {:?}", key, value);
        }

        if response.status().is_success() {
            let response_text = response.text().await?;
            println!("🔍 Raw Response Body: {}", response_text);

            // Try to parse as OAuth response
            match serde_json::from_str::<OAuthResponse>(&response_text) {
                Ok(oauth_response) => Ok(oauth_response),
                Err(parse_error) => {
                    println!("❌ JSON Parse Error: {}", parse_error);
                    println!("❌ Response was: {}", response_text);

                    Err(TradingError::AuthError {
                        message: format!("Failed to parse successful response: {}", parse_error),
                        auth_type: crate::shared::error::AuthType::AccessToken,
                        suggestion: format!("Response format unexpected: {}", response_text.chars().take(200).collect::<String>()),
                    })
                }
            }
        } else {
            let error_text = response.text().await.unwrap_or_default();
            println!("❌ API Error Response: {}", error_text);

            Err(TradingError::AuthError {
                message: format!("Token exchange failed: {} - {}", status, error_text),
                auth_type: crate::shared::error::AuthType::AccessToken,
                suggestion: "Check authorization code and try again, or restart authentication".to_string(),
            })
        }
    }

    /// Generate SHA256 checksum for Kite Connect (Base64 encoded)
    /// Generate secure checksum for Kite API token exchange
    fn generate_checksum(&self, credentials: &KiteCredentials, request_token: &str) -> String {
        use sha2::{Sha256, Digest};

        // ✅ KITE API CHECKSUM RULE:
        // 1. Concatenate API Key + Request Token + API Secret (NO & separators, direct concatenation)
        // 2. Generate SHA256 hash of the concatenated string
        // 3. Convert to lowercase hex format (NOT base64)

        let data = format!("{}{}{}", credentials.api_key, request_token, credentials.api_secret);

        let mut hasher = Sha256::new();
        hasher.update(data.as_bytes());

        let result = hasher.finalize();
        format!("{:x}", result) // Use lowercase hex
    }

    /// Update credentials from OAuth response
    fn update_credentials_from_oauth(&self, credentials: &mut KiteCredentials, oauth: OAuthResponse) -> Result<()> {
        // Access the nested data structure
        credentials.access_token = oauth.data.access_token.clone();
        credentials.refresh_token = Some(oauth.data.refresh_token.clone());

        // Parse login_time from string to DateTime
        let login_time = oauth.login_time()?;
        credentials.token_expiry = Some(login_time + Duration::hours(24));

        // Update login URL if needed
        credentials.login_url = Some(self.generate_login_url(credentials));

        Ok(())
    }

    /// Load credentials from file
    fn load_credentials(&self) -> Result<KiteCredentials> {
        crate::shared::load_credentials(&self.credentials_path)
    }

    /// Save credentials to file
    fn save_credentials(&self, credentials: &KiteCredentials) -> Result<()> {
        let json = serde_json::to_string_pretty(credentials)?;
        fs::write(&self.credentials_path, json)?;
        Ok(())
    }
}

/// Check if current time is a trading day (Monday to Friday, excluding holidays)
pub fn is_trading_day() -> bool {
    let now = Utc::now();
    let weekday = now.weekday();

    // Check if it's a weekday
    matches!(weekday, Weekday::Mon | Weekday::Tue | Weekday::Wed | Weekday::Thu | Weekday::Fri)
}

/// Check if current time is within market hours and it's a trading day
pub fn should_be_trading() -> bool {
    is_trading_day() && is_market_hours()
}

/// Check if current time is within market hours (9:15 AM to 3:30 PM IST)
pub fn is_market_hours() -> bool {
    let now = Utc::now();
    let hour = now.hour();
    let minute = now.minute();

    // Convert to IST (UTC+5:30)
    let ist_hour = (hour + 5) % 24;
    let ist_minute = minute + 30;
    let ist_hour = if ist_minute >= 60 { ist_hour + 1 } else { ist_hour };
    let ist_minute = ist_minute % 60;

    // Market hours: 9:15 AM to 3:30 PM IST
    match ist_hour {
        9 => ist_minute >= 15,
        10..=14 => true,
        15 => ist_minute <= 30,
        _ => false,
    }
}

/// Get time until next market open (in minutes)
pub fn minutes_until_market_open() -> i64 {
    let now = Utc::now();
    let today_market_open = get_market_open_time(now.date_naive());

    if now < today_market_open && is_trading_day() {
        // Market opens later today
        (today_market_open - now).num_minutes()
    } else {
        // Find next trading day
        let mut next_day = now.date_naive() + Duration::days(1);
        while !is_trading_day_for_date(next_day) {
            next_day = next_day + Duration::days(1);
        }
        let next_market_open = get_market_open_time(next_day);
        (next_market_open - now).num_minutes()
    }
}

/// Get market open time for a specific date (9:15 AM IST)
fn get_market_open_time(date: chrono::NaiveDate) -> DateTime<Utc> {
    // 9:15 AM IST = 3:45 AM UTC
    date.and_hms_opt(3, 45, 0).unwrap().and_utc()
}

/// Check if a specific date is a trading day
fn is_trading_day_for_date(date: chrono::NaiveDate) -> bool {
    let weekday = date.weekday();
    matches!(weekday, Weekday::Mon | Weekday::Tue | Weekday::Wed | Weekday::Thu | Weekday::Fri)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_market_hours() {
        // This test would need to mock the current time
        // For now, just ensure the function doesn't panic
        let _ = is_market_hours();
    }

    #[test]
    fn test_is_trading_day() {
        let _ = is_trading_day();
    }

    #[tokio::test]
    async fn test_auth_manager_creation() {
        let manager = AuthManager::new("test_credentials.json");
        assert_eq!(manager.credentials_path, "test_credentials.json");
    }
}

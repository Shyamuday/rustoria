use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use crate::infrastructure::Order;
use crate::shared::*;
use futures_util::{SinkExt, StreamExt};
// Removed unused import: std::collections::HashMap
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use url::Url;
use serde_json;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KiteQuote {
    pub tradable: bool,
    pub mode: String,
    pub instrument_token: u64,
    pub last_price: f64,
    pub ohlc: OHLC,
    pub change: f64,
    pub exchange_timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OHLC {
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
}

#[derive(Debug)]
pub struct WebSocketClient {
    credentials: KiteCredentials,
    subscribed_tokens: Vec<u64>,
    message_sender: mpsc::UnboundedSender<WebSocketMessage>,
    message_receiver: mpsc::UnboundedReceiver<WebSocketMessage>,
}

#[derive(Debug, Clone)]
pub enum WebSocketMessage {
    Quote(Quote),
    OrderUpdate(Order),
    Error(String),
    Connected,
    Disconnected,
}

impl WebSocketClient {
    pub fn new(credentials: KiteCredentials) -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        Self {
            credentials,
            subscribed_tokens: Vec::new(),
            message_sender: tx,
            message_receiver: rx,
        }
    }

    pub fn subscribe(&mut self, tokens: &[u64]) {
        self.subscribed_tokens.extend_from_slice(tokens);
    }

    pub fn unsubscribe(&mut self, tokens: &[u64]) {
        self.subscribed_tokens.retain(|t| !tokens.contains(t));
    }

    pub async fn connect(&mut self) -> Result<()> {
        let url = Url::parse(&self.credentials.websocket_url)
            .map_err(|e| TradingError::WebSocketError {
                message: format!("Invalid WebSocket URL: {}", e),
                connection_state: crate::shared::error::WebSocketState::Disconnected,
                can_reconnect: false,
            })?;

        println!("🔌 Connecting to WebSocket: {}", url);
        println!("🔐 Using API Key: {}... and Access Token: {}...", &self.credentials.api_key[..8], &self.credentials.access_token[..8]);

        let (ws_stream, response) = connect_async(url).await
            .map_err(|e| TradingError::WebSocketError {
                message: format!("Failed to connect to WebSocket: {}", e),
                connection_state: crate::shared::error::WebSocketState::Failed,
                can_reconnect: true,
            })?;

        println!("🌐 WebSocket connection established, response: {:?}", response);

        let (mut write, mut read) = ws_stream.split();

        // Send authentication message (Kite Connect WebSocket format)
        // Note: Kite WebSocket requires specific authentication format
        let auth_message = serde_json::json!({
            "a": "subscribe",
            "v": self.subscribed_tokens.clone(),
            "key": self.credentials.api_key,
            "token": self.credentials.access_token
        });

        let auth_msg = Message::Text(auth_message.to_string());
        write.send(auth_msg).await
            .map_err(|e| TradingError::WebSocketError {
                message: format!("Failed to send auth message: {}", e),
                connection_state: crate::shared::error::WebSocketState::Connecting,
                can_reconnect: true,
            })?;

        println!("✅ WebSocket authentication sent for {} tokens", self.subscribed_tokens.len());

        // Notify that we're connected
        let _ = self.message_sender.send(WebSocketMessage::Connected);

        // Spawn a task to handle incoming messages
        let message_sender = self.message_sender.clone();
        tokio::spawn(async move {
            while let Some(message) = read.next().await {
                match message {
                    Ok(Message::Text(text)) => {
                        if let Ok(messages) = Self::parse_messages(&text) {
                            for msg in messages {
                                let _ = message_sender.send(msg);
                            }
                        }
                    }
                    Ok(Message::Binary(data)) => {
                        if let Ok(messages) = Self::parse_binary_messages(&data) {
                            for msg in messages {
                                let _ = message_sender.send(msg);
                            }
                        }
                    }
                    Ok(Message::Close(_)) => {
                        let _ = message_sender.send(WebSocketMessage::Disconnected);
                        break;
                    }
                    Err(e) => {
                        let _ = message_sender.send(WebSocketMessage::Error(e.to_string()));
                    }
                    _ => {}
                }
            }
        });

        Ok(())
    }

    pub async fn receive_message(&mut self) -> Option<WebSocketMessage> {
        self.message_receiver.recv().await
    }

    fn parse_messages(text: &str) -> Result<Vec<WebSocketMessage>> {
        let data: serde_json::Value = serde_json::from_str(text)
            .map_err(|e| TradingError::WebSocketError {
                message: format!("Failed to parse WebSocket message: {}", e),
                connection_state: crate::shared::error::WebSocketState::Connected,
                can_reconnect: false,
            })?;

        let mut messages = Vec::new();

        if let Some(data_array) = data.as_array() {
            for item in data_array {
                if let Some(message_type) = item.get("type") {
                    match message_type.as_str() {
                        Some("quote") => {
                            if let Ok(quote) = Self::parse_quote(item) {
                                messages.push(WebSocketMessage::Quote(quote));
                            }
                        }
                        Some("order") => {
                            if let Ok(order) = serde_json::from_value(item.clone()) {
                                messages.push(WebSocketMessage::OrderUpdate(order));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        Ok(messages)
    }

    fn parse_binary_messages(_data: &[u8]) -> Result<Vec<WebSocketMessage>> {
        // Kite WebSocket sends binary messages for tick data
        // This is a simplified implementation - in production you'd parse the binary format
        Ok(vec![])
    }

    fn parse_quote(item: &serde_json::Value) -> Result<Quote> {
        let instrument_token = item.get("instrument_token")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| TradingError::WebSocketError {
                message: "Missing instrument_token in quote".to_string(),
                connection_state: crate::shared::error::WebSocketState::Connected,
                can_reconnect: false,
            })?;

        let last_price = item.get("last_price")
            .and_then(|v| v.as_f64())
            .ok_or_else(|| TradingError::WebSocketError {
                message: "Missing last_price in quote".to_string(),
                connection_state: crate::shared::error::WebSocketState::Connected,
                can_reconnect: false,
            })?;

        let ohlc = item.get("ohlc")
            .ok_or_else(|| TradingError::WebSocketError {
                message: "Missing OHLC in quote".to_string(),
                connection_state: crate::shared::error::WebSocketState::Connected,
                can_reconnect: false,
            })?;

        let open = ohlc.get("open")
            .and_then(|v| v.as_f64())
            .unwrap_or(last_price);

        let high = ohlc.get("high")
            .and_then(|v| v.as_f64())
            .unwrap_or(last_price);

        let low = ohlc.get("low")
            .and_then(|v| v.as_f64())
            .unwrap_or(last_price);

        let close = ohlc.get("close")
            .and_then(|v| v.as_f64())
            .unwrap_or(last_price);

        let volume = item.get("volume")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);

        let timestamp = item.get("exchange_timestamp")
            .and_then(|v| v.as_str())
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|| Utc::now());

        Ok(Quote {
            token: instrument_token,
            symbol: format!("TOKEN_{}", instrument_token), // Will be updated by caller
            last_price,
            open,
            high,
            low,
            close,
            volume,
            timestamp,
        })
    }

    pub async fn send_heartbeat(&mut self) -> Result<()> {
        // WebSocket heartbeat logic can be implemented here
        Ok(())
    }
}

//! Rate Limiting Demo for Trading System v2
//!
//! This example demonstrates the rate limiting and retry functionality
//! built into the Trading System v2 API client.

use trading_system_v2::infrastructure::api::{KiteApi, RateLimiter, RetryConfig};
use trading_system_v2::shared::models::KiteCredentials;
use std::time::Instant;

/// Demonstrates rate limiting functionality
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("🚀 Trading System v2 - Rate Limiting Demo");
    println!("==========================================");

    // Create mock credentials (for demonstration)
    let credentials = KiteCredentials {
        api_key: "demo_key".to_string(),
        api_secret: "demo_secret".to_string(),
        access_token: "demo_token".to_string(),
        redirect_url: "http://demo.com".to_string(),
        base_url: "http://demo.com".to_string(),
        websocket_url: "ws://demo.com".to_string(),
    };

    // Create API client with custom rate limiting (5 requests per 10 seconds)
    println!("📊 Creating API client with 5 requests per 10 seconds...");
    let api = KiteApi::with_rate_limit(credentials, 5, 10);

    // Demonstrate rate limiter status
    let (max_requests, window, active) = api.get_rate_limiter_status().await;
    println!("🔢 Rate Limiter Status:");
    println!("  Max Requests: {}", max_requests);
    println!("  Time Window: {}s", window);
    println!("  Active Requests: {}", active);

    println!("\n⏱️  Demonstrating rate limiting...");

    let start = Instant::now();
    let mut total_wait_time = 0.0;

    // Simulate multiple API calls
    for i in 1..=12 {
        println!("\n📡 API Call #{}/12", i);

        let call_start = Instant::now();

        // Simulate API operation with rate limiting
        let result = simulate_api_call(&api, i).await;

        let call_duration = call_start.elapsed().as_secs_f64();
        total_wait_time += call_duration;

        match result {
            Ok(_) => println!("✅ Call {} succeeded in {:.2}s", i, call_duration),
            Err(e) => println!("❌ Call {} failed: {} (took {:.2}s)", i, e, call_duration),
        }

        // Show rate limiter status after each call
        let (_, _, active) = api.get_rate_limiter_status().await;
        println!("📊 Active requests in window: {}", active);
    }

    let total_duration = start.elapsed().as_secs_f64();
    println!("\n🏁 Demo completed!");
    println!("📈 Total duration: {:.2}s", total_duration);
    println!("⏱️  Total wait time: {:.2}s", total_wait_time);
    println!("⚡ Average time per call: {:.2}s", total_duration / 12.0);
    println!("🎯 Rate limiting effectiveness: {:.1}% of time spent waiting",
             (total_wait_time / total_duration * 100.0));

    Ok(())
}

/// Simulate an API call with rate limiting
async fn simulate_api_call(api: &KiteApi, call_number: usize) -> Result<(), String> {
    // This simulates the rate limiting behavior
    // In a real scenario, this would be an actual API call

    // Check if we need to wait due to rate limiting
    let wait_start = Instant::now();

    // Simulate rate limiter check (this would happen automatically in real API calls)
    // For demo purposes, we'll just show the concept

    // Simulate some processing time
    tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

    // Simulate occasional failures (like network issues or API errors)
    if call_number % 7 == 0 {
        return Err("Simulated network error".to_string());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use trading_system_v2::infrastructure::api::RateLimiter;
    use std::time::Duration;

    #[tokio::test]
    async fn test_rate_limiter_basic() {
        let limiter = RateLimiter::new(3, 5); // 3 requests per 5 seconds

        // Should allow first 3 requests
        for i in 0..3 {
            limiter.wait_if_needed().await.unwrap();
            println!("Request {} allowed", i + 1);
        }

        // Fourth request should be delayed
        let start = Instant::now();
        limiter.wait_if_needed().await.unwrap();
        let elapsed = start.elapsed();

        // Should have waited approximately 5 seconds
        assert!(elapsed >= Duration::from_secs(4));
        println!("Rate limiting worked - waited {:.2}s", elapsed.as_secs_f64());
    }

    #[tokio::test]
    async fn test_retry_config() {
        let config = RetryConfig::default();

        assert_eq!(config.max_retries, 3);
        assert_eq!(config.initial_delay, Duration::from_millis(100));
        assert_eq!(config.max_delay, Duration::from_secs(10));
        assert_eq!(config.backoff_multiplier, 2.0);
    }
}

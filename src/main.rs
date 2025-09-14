use std::process;

mod shared;
mod infrastructure;
mod core;
mod application;

use application::*;
use crate::infrastructure::api::ApiClient;

#[tokio::main]
async fn main() -> shared::Result<()> {
    println!("🚀 Trading System v2 - Clean Architecture");
    println!("========================================");

    // Parse command line arguments
    let command = parse_args();

    match command {
        CliCommand::Trade => {
            run_trading().await?;
        }
        CliCommand::Backtest => {
            run_backtest().await?;
        }
        CliCommand::Status => {
            show_status().await?;
        }
        CliCommand::ListStrategies => {
            list_strategies();
        }
        CliCommand::ListTokens => {
            list_tokens().await?;
        }
        CliCommand::DownloadData => {
            download_historical_data().await?;
        }
    }

    Ok(())
}

async fn run_trading() -> shared::Result<()> {
    println!("📈 Starting Live Trading System...");

    // Load credentials with automatic authentication
    let credentials = match shared::load_credentials_with_auth("trading_credentials.json").await {
        Ok(creds) => creds,
        Err(e) => {
            eprintln!("❌ Failed to authenticate: {}", e);
            eprintln!("💡 Please check your credentials and internet connection");
            process::exit(1);
        }
    };

    println!("✅ Authentication successful - Session is valid");

    // Load tokens
    let tokens = match shared::load_tokens("tradable_tokens.json") {
        Ok(toks) => toks,
        Err(e) => {
            eprintln!("❌ Failed to load tokens: {}", e);
            eprintln!("💡 Make sure tradable_tokens.json exists");
            process::exit(1);
        }
    };

    println!("✅ Loaded {} tokens", tokens.len());

    // Check if we're in trading hours
    if !shared::is_trading_hours() {
        println!("⚠️  Warning: Not in trading hours (9:15 AM - 3:30 PM IST)");
        println!("💡 System will still connect but may not receive live data");
    }

    // Create trading engine
    let engine = core::trading::TradingEngine::new(credentials, tokens);

    // Start trading
    if let Err(e) = engine.start().await {
        eprintln!("❌ Failed to start trading engine: {}", e);
        return Err(e);
    }

    // Keep running
    println!("✅ Trading system started successfully!");
    println!("💡 Press Ctrl+C to stop");

    // Wait indefinitely
    tokio::signal::ctrl_c().await?;
    println!("\n🛑 Shutting down...");

    engine.stop().await?;
    println!("✅ Trading system stopped");

    Ok(())
}

async fn run_backtest() -> shared::Result<()> {
    println!("📊 Starting Backtest System...");

    let backtest_engine = application::backtest::BacktestEngine::new();

    // Get available symbols
    let symbols = backtest_engine.list_available_symbols()?;

    if symbols.is_empty() {
        println!("❌ No historical data found");
        println!("💡 Place historical data files in ./data/historical/ directory");
        println!("   Format: SYMBOL_1h_candles.json");
        return Ok(());
    }

    println!("📁 Available symbols: {:?}", symbols);

    // Run backtest on first available symbol with both strategies
    let symbol = &symbols[0];
    println!("🎯 Running backtests on {}", symbol);

    // MA Strategy
    println!("\n📈 Testing MA Crossover Strategy:");
    let ma_result = backtest_engine.run_backtest(symbol, "ma").await?;
    println!("   Win Rate: {:.1}%", ma_result.win_rate * 100.0);
    println!("   Total P&L: {:.2}", ma_result.total_pnl);
    println!("   Signals: {}", ma_result.total_signals);

    // RSI Strategy
    println!("\n📊 Testing RSI Strategy:");
    let rsi_result = backtest_engine.run_backtest(symbol, "rsi").await?;
    println!("   Win Rate: {:.1}%", rsi_result.win_rate * 100.0);
    println!("   Total P&L: {:.2}", rsi_result.total_pnl);
    println!("   Signals: {}", rsi_result.total_signals);

    // Compare strategies
    println!("\n🏆 Strategy Comparison:");
    if ma_result.total_pnl > rsi_result.total_pnl {
        println!("   📈 MA Crossover performed better");
    } else if rsi_result.total_pnl > ma_result.total_pnl {
        println!("   📊 RSI Strategy performed better");
    } else {
        println!("   🤝 Both strategies performed similarly");
    }

    Ok(())
}

async fn show_status() -> shared::Result<()> {
    println!("📊 System Status");
    println!("================");

    // Check authentication and session
    match shared::load_credentials_with_auth("trading_credentials.json").await {
        Ok(creds) => {
            println!("✅ Authentication: Valid");
            println!("   API Key: {}...{}", &creds.api_key[..8], &creds.api_key[creds.api_key.len()-4..]);

            // Show token expiry info
            if let Some(expiry) = creds.token_expiry {
                let now = chrono::Utc::now();
                let time_until_expiry = expiry.signed_duration_since(now);
                if time_until_expiry > chrono::Duration::zero() {
                    println!("   Token expires: {} (in {:.1} hours)",
                        expiry.format("%Y-%m-%d %H:%M UTC"),
                        time_until_expiry.num_minutes() as f64 / 60.0
                    );
                } else {
                    println!("   ⚠️  Token expired: {}", expiry.format("%Y-%m-%d %H:%M UTC"));
                }
            } else {
                println!("   ⚠️  No token expiry information");
            }
        }
        Err(e) => {
            println!("❌ Authentication: Failed - {}", e);
            println!("💡 Run the system to trigger automatic authentication");
        }
    }

    // Check tokens
    match shared::load_tokens("tradable_tokens.json") {
        Ok(tokens) => {
            println!("✅ Tokens: {} loaded", tokens.len());
        }
        Err(e) => {
            println!("❌ Tokens: Failed to load - {}", e);
        }
    }

    // Check data directory
    let data_engine = application::backtest::BacktestEngine::new();
    match data_engine.list_available_symbols() {
        Ok(symbols) => {
            println!("✅ Historical Data: {} symbols available", symbols.len());
            if !symbols.is_empty() {
                println!("   Sample symbols: {:?}", &symbols[..symbols.len().min(5)]);
            }
        }
        Err(e) => {
            println!("❌ Historical Data: {}", e);
        }
    }

    // Check trading hours
    if shared::is_trading_hours() {
        println!("✅ Trading Hours: Active (9:15 AM - 3:30 PM IST)");
    } else {
        println!("⚠️  Trading Hours: Inactive");
    }

    Ok(())
}

fn list_strategies() {
    println!("📋 Available Strategies");
    println!("=======================");
    println!("1. MA Crossover (ma)");
    println!("   - Fast MA: 5 periods");
    println!("   - Slow MA: 20 periods");
    println!("   - Risk: 2% per trade");
    println!();
    println!("2. RSI Strategy (rsi)");
    println!("   - Period: 14");
    println!("   - Overbought: 70");
    println!("   - Oversold: 30");
    println!("   - Risk: 1.5% per trade");
}

async fn list_tokens() -> shared::Result<()> {
    println!("📋 Available Trading Tokens");
    println!("===========================");

    match shared::load_tokens("tradable_tokens.json") {
        Ok(tokens) => {
            println!("Total tokens: {}", tokens.len());
            println!();

            // Show first 10 tokens
            for (i, token) in tokens.iter().enumerate().take(10) {
                println!("{:2}. {:<15} {:<10} ₹{:<8.2}",
                    i + 1,
                    token.symbol,
                    format!("({})", token.token),
                    token.price
                );
            }

            if tokens.len() > 10 {
                println!("... and {} more tokens", tokens.len() - 10);
            }
        }
        Err(e) => {
            println!("❌ Failed to load tokens: {}", e);
            println!("💡 Make sure tradable_tokens.json exists");
        }
    }

    Ok(())
}

async fn download_historical_data() -> shared::Result<()> {
    println!("📥 Historical Data Downloader");
    println!("============================");

    // Load credentials with automatic authentication
    let credentials = match shared::load_credentials_with_auth("trading_credentials.json").await {
        Ok(creds) => creds,
        Err(e) => {
            eprintln!("❌ Failed to authenticate: {}", e);
            process::exit(1);
        }
    };

    // Load tokens
    let tokens = match shared::load_tokens("tradable_tokens.json") {
        Ok(toks) => toks,
        Err(e) => {
            eprintln!("❌ Failed to load tokens: {}", e);
            process::exit(1);
        }
    };

    // Create API client
    let api: std::sync::Arc<infrastructure::KiteApi> =
        std::sync::Arc::new(infrastructure::KiteApi::new(credentials));

    // Create data storage
    let storage = infrastructure::DataStorage::new("./data/historical");

    // Get command line arguments
    let args: Vec<String> = std::env::args().collect();

    // Check if a specific symbol is provided
    let mut symbol_to_download: Option<String> = None;
    let mut days = 365; // Default 365 days

    // Parse arguments (simple parsing for now)
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--symbol" || args[i] == "-s" {
            if i + 1 < args.len() {
                symbol_to_download = Some(args[i + 1].clone());
                i += 2;
                continue;
            }
        } else if args[i] == "--days" || args[i] == "-d" {
            if i + 1 < args.len() {
                if let Ok(d) = args[i + 1].parse::<u32>() {
                    days = d;
                }
                i += 2;
                continue;
            }
        }
        i += 1;
    }

    if let Some(symbol) = symbol_to_download {
        // Download data for specific symbol
        println!("📥 Downloading historical data for {} ({} days)", symbol, days);

        // Find the token for this symbol
        let token_info = tokens.iter().find(|t| t.symbol == symbol);
        if token_info.is_none() {
            eprintln!("❌ Symbol {} not found in token list", symbol);
            return Ok(());
        }

        let token_info = token_info.unwrap();

        match api.download_historical_data(&token_info.symbol, token_info.token, days).await {
            Ok(candles) => {
                // Save hourly data
                if let Err(e) = storage.save_candles(&token_info.symbol, &candles) {
                    eprintln!("❌ Failed to save hourly data for {}: {}", token_info.symbol, e);
                } else {
                    println!("✅ Saved {} hourly candles for {}", candles.len(), token_info.symbol);
                }

                // Convert to daily data and save
                let daily_candles = storage.convert_hourly_to_daily(&candles);
                if let Err(e) = storage.save_daily_candles(&token_info.symbol, &daily_candles) {
                    eprintln!("❌ Failed to save daily data for {}: {}", token_info.symbol, e);
                } else {
                    println!("✅ Saved {} daily candles for {}", daily_candles.len(), token_info.symbol);
                }
            }
            Err(e) => {
                eprintln!("❌ Failed to download data for {}: {}", token_info.symbol, e);
            }
        }
    } else {
        // Download data for all tokens
        println!("📊 Downloading historical data for {} tokens ({} days each)", tokens.len(), days);

        for (i, token) in tokens.iter().enumerate() {
            println!("📥 [{}/{}] Downloading {}...", i + 1, tokens.len(), token.symbol);

            match api.download_historical_data(&token.symbol, token.token, days).await {
                Ok(candles) => {
                    // Save hourly data
                    if let Err(e) = storage.save_candles(&token.symbol, &candles) {
                        eprintln!("❌ Failed to save hourly data for {}: {}", token.symbol, e);
                    } else {
                        println!("✅ Saved {} hourly candles for {}", candles.len(), token.symbol);
                    }

                    // Convert to daily data and save
                    let daily_candles = storage.convert_hourly_to_daily(&candles);
                    if let Err(e) = storage.save_daily_candles(&token.symbol, &daily_candles) {
                        eprintln!("❌ Failed to save daily data for {}: {}", token.symbol, e);
                    } else {
                        println!("✅ Saved {} daily candles for {}", daily_candles.len(), token.symbol);
                    }
                }
                Err(e) => {
                    eprintln!("❌ Failed to download data for {}: {}", token.symbol, e);
                }
            }

            // Small delay to avoid overwhelming the system
            tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
        }
    }

    println!("🎉 Historical data download completed!");
    Ok(())
}

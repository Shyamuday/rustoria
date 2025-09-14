use clap::{Arg, Command};
use crate::shared::*;

#[derive(Debug)]
pub enum CliCommand {
    Trade,
    Backtest,
    Status,
    ListStrategies,
    ListTokens,
    DownloadData,
}

pub fn create_cli() -> Command {
    Command::new("trading-system-v2")
        .version("0.1.0")
        .author("Trading System Team")
        .about("Clean and modular automated trading system")
        .subcommand(
            Command::new("trade")
                .about("Start live trading")
                .alias("t")
        )
        .subcommand(
            Command::new("backtest")
                .about("Run backtest on historical data")
                .alias("b")
                .arg(
                    Arg::new("strategy")
                        .short('s')
                        .long("strategy")
                        .help("Strategy to use (ma, rsi)")
                        .default_value("ma")
                )
                .arg(
                    Arg::new("symbol")
                        .short('y')
                        .long("symbol")
                        .help("Symbol to backtest")
                )
        )
        .subcommand(
            Command::new("status")
                .about("Show system status")
        )
        .subcommand(
            Command::new("strategies")
                .about("List available strategies")
        )
        .subcommand(
            Command::new("tokens")
                .about("List available tokens")
        )
        .subcommand(
            Command::new("download")
                .about("Download historical data")
                .alias("dl")
                .arg(
                    Arg::new("symbol")
                        .short('s')
                        .long("symbol")
                        .help("Symbol to download (e.g., RELIANCE). If not provided, downloads all tokens")
                        .required(false)
                )
                .arg(
                    Arg::new("days")
                        .short('d')
                        .long("days")
                        .help("Number of days of data to download")
                        .default_value("365")
                )
        )
}

pub fn parse_args() -> CliCommand {
    let app = create_cli();
    let matches = app.get_matches();

    match matches.subcommand() {
        Some(("trade", _)) => CliCommand::Trade,
        Some(("backtest", _)) => CliCommand::Backtest,
        Some(("status", _)) => CliCommand::Status,
        Some(("strategies", _)) => CliCommand::ListStrategies,
        Some(("tokens", _)) => CliCommand::ListTokens,
        Some(("download", _)) => CliCommand::DownloadData,
        _ => CliCommand::Trade, // Default to trading
    }
}

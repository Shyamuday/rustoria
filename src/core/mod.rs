pub mod trading;
pub mod strategies;
pub mod risk;

// Re-export main types
// Removed unused imports: TradingEngine, RiskManager
pub use strategies::{Strategy, SimpleMAStrategy, RSIStrategy};

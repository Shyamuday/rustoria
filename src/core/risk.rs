use crate::shared::*;
use std::collections::HashMap;

#[derive(Debug)]
pub struct RiskManager {
    max_daily_loss: f64,
    max_single_trade_risk: f64,
    max_positions: usize,
    daily_pnl: f64,
    active_positions: HashMap<u64, Position>,
}

impl RiskManager {
    pub fn new(max_daily_loss: f64, max_single_trade_risk: f64, max_positions: usize) -> Self {
        Self {
            max_daily_loss,
            max_single_trade_risk,
            max_positions,
            daily_pnl: 0.0,
            active_positions: HashMap::new(),
        }
    }

    pub fn can_open_position(&self, token: u64, entry_price: f64, stop_loss: f64) -> Result<bool> {
        // Check maximum positions limit
        if self.active_positions.len() >= self.max_positions {
            return Ok(false);
        }

        // Check if position already exists
        if self.active_positions.contains_key(&token) {
            return Err(TradingError::RiskError {
                message: "Position already exists for this token".to_string(),
                risk_type: crate::shared::error::RiskType::Concentration,
                current_value: 1.0,
                threshold: 1.0,
            });
        }

        // Calculate risk for this trade
        let risk_amount = (entry_price - stop_loss).abs();

        // Check single trade risk limit
        if risk_amount > self.max_single_trade_risk * entry_price {
            return Ok(false);
        }

        // Check if adding this position would exceed daily loss limit
        // This is a conservative check - we assume the worst case
        let potential_loss = self.daily_pnl - risk_amount;
        if potential_loss < -self.max_daily_loss {
            return Ok(false);
        }

        Ok(true)
    }

    pub fn open_position(&mut self, position: Position) -> Result<()> {
        if !self.can_open_position(position.token, position.current_price, 0.0)? {
            return Err(TradingError::RiskError {
                message: "Cannot open position due to risk limits".to_string(),
                risk_type: crate::shared::error::RiskType::PositionSize,
                current_value: self.active_positions.len() as f64 + 1.0,
                threshold: self.max_positions as f64,
            });
        }

        self.active_positions.insert(position.token, position);
        Ok(())
    }

    pub fn close_position(&mut self, token: u64, exit_price: f64) -> Result<f64> {
        if let Some(position) = self.active_positions.remove(&token) {
            let pnl = (exit_price - position.current_price) * position.quantity as f64;
            self.daily_pnl += pnl;
            Ok(pnl)
        } else {
            Err(TradingError::RiskError {
                message: "Position not found".to_string(),
                risk_type: crate::shared::error::RiskType::Concentration,
                current_value: 0.0,
                threshold: 1.0,
            })
        }
    }

    pub fn update_position(&mut self, token: u64, current_price: f64) -> Result<()> {
        if let Some(position) = self.active_positions.get_mut(&token) {
            position.current_price = current_price;

            // Calculate unrealized P&L
            let unrealized_pnl = (current_price - position.average_price) * position.quantity as f64;
            position.pnl = unrealized_pnl;
            position.pnl_percentage = (unrealized_pnl / (position.average_price * position.quantity as f64)) * 100.0;
        }

        Ok(())
    }

    pub fn calculate_position_size(&self, capital: f64, entry_price: f64, stop_loss: f64) -> u32 {
        let risk_amount = (entry_price - stop_loss).abs();
        if risk_amount == 0.0 {
            return 0;
        }

        let max_risk_amount = capital * self.max_single_trade_risk;
        let position_size = max_risk_amount / risk_amount;

        position_size.floor() as u32
    }

    pub fn get_portfolio_value(&self) -> f64 {
        let mut total_value = 0.0;
        for position in self.active_positions.values() {
            total_value += position.current_price * position.quantity as f64;
        }
        total_value
    }

    pub fn get_total_risk(&self) -> f64 {
        let mut total_risk = 0.0;
        for position in self.active_positions.values() {
            // Simplified risk calculation - could be enhanced
            total_risk += position.quantity as f64 * position.current_price * 0.02; // 2% risk assumption
        }
        total_risk
    }

    pub fn should_stop_trading(&self) -> bool {
        // Stop if daily loss limit exceeded
        self.daily_pnl < -self.max_daily_loss
    }

    pub fn get_risk_status(&self) -> String {
        let portfolio_value = self.get_portfolio_value();
        let total_risk = self.get_total_risk();

        format!(
            "Portfolio: {}, Risk: {}, Daily P&L: {}, Positions: {}",
            format_currency(portfolio_value),
            format_currency(total_risk),
            format_currency(self.daily_pnl),
            self.active_positions.len()
        )
    }

    pub fn reset_daily_pnl(&mut self) {
        self.daily_pnl = 0.0;
    }

    pub fn get_active_positions(&self) -> &HashMap<u64, Position> {
        &self.active_positions
    }
}

use serde::{Deserialize, Serialize};

use crate::evaluator::{evaluate_expression, AngleMode, Number};
use crate::lexer::CalcError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpnItemView {
    pub register: String,
    pub formatted: String,
    pub fraction: Option<String>,
    pub float_value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpnStateView {
    pub stack: Vec<RpnItemView>,
    pub can_undo: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RpnEngine {
    stack: Vec<Number>,
    history: Vec<Vec<Number>>,
}

impl RpnEngine {
    pub fn new() -> Self {
        Self::default()
    }

    fn save_snapshot(&mut self) {
        if self.history.len() >= 32 {
            self.history.remove(0);
        }
        self.history.push(self.stack.clone());
    }

    pub fn view(&self) -> RpnStateView {
        let len = self.stack.len();
        let stack = self
            .stack
            .iter()
            .enumerate()
            .map(|(idx, num)| {
                let depth_from_top = len - 1 - idx;
                let register = match depth_from_top {
                    0 => "X".to_string(),
                    1 => "Y".to_string(),
                    2 => "Z".to_string(),
                    3 => "T".to_string(),
                    n => format!("S{}", n + 1),
                };
                RpnItemView {
                    register,
                    formatted: num.format_clean(),
                    fraction: num.to_fraction_string(),
                    float_value: num.float,
                }
            })
            .collect();

        RpnStateView {
            stack,
            can_undo: !self.history.is_empty(),
        }
    }

    pub fn push_input(&mut self, input: &str, angle_mode: AngleMode) -> Result<RpnStateView, CalcError> {
        let resp = evaluate_expression(input, angle_mode)?;
        let num = if let Ok(d) = resp.formatted.parse::<rust_decimal::Decimal>() {
            Number::from_decimal(d)
        } else {
            Number::from_f64(resp.float_value)?
        };
        self.save_snapshot();
        self.stack.push(num);
        Ok(self.view())
    }

    pub fn apply_op(&mut self, op: &str, angle_mode: AngleMode) -> Result<RpnStateView, CalcError> {
        let lower = op.to_ascii_lowercase();
        match lower.as_str() {
            "undo" => {
                if let Some(prev) = self.history.pop() {
                    self.stack = prev;
                }
                return Ok(self.view());
            }
            "clear" => {
                if !self.stack.is_empty() {
                    self.save_snapshot();
                    self.stack.clear();
                }
                return Ok(self.view());
            }
            "dup" | "enter" => {
                let x = *self
                    .stack
                    .last()
                    .ok_or(CalcError::StackUnderflow { needed: 1 })?;
                self.save_snapshot();
                self.stack.push(x);
                return Ok(self.view());
            }
            "drop" => {
                if self.stack.is_empty() {
                    return Err(CalcError::StackUnderflow { needed: 1 });
                }
                self.save_snapshot();
                self.stack.pop();
                return Ok(self.view());
            }
            "swap" => {
                if self.stack.len() < 2 {
                    return Err(CalcError::StackUnderflow { needed: 2 });
                }
                self.save_snapshot();
                let len = self.stack.len();
                self.stack.swap(len - 1, len - 2);
                return Ok(self.view());
            }
            "roll_down" => {
                if self.stack.len() >= 2 {
                    self.save_snapshot();
                    if let Some(top) = self.stack.pop() {
                        self.stack.insert(0, top);
                    }
                }
                return Ok(self.view());
            }
            "roll_up" => {
                if self.stack.len() >= 2 {
                    self.save_snapshot();
                    let bottom = self.stack.remove(0);
                    self.stack.push(bottom);
                }
                return Ok(self.view());
            }
            "sum_all" => {
                if self.stack.is_empty() {
                    return Ok(self.view());
                }
                self.save_snapshot();
                let mut sum = 0.0;
                for v in &self.stack {
                    sum += v.float;
                }
                self.stack.clear();
                self.stack.push(Number::from_f64(sum)?);
                return Ok(self.view());
            }
            // Unary operations on X
            "neg" | "inv" | "sqrt" | "cbrt" | "sq" | "fact" | "ln" | "log10" | "log2" | "exp"
            | "pow10" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "abs" => {
                let x = *self
                    .stack
                    .last()
                    .ok_or(CalcError::StackUnderflow { needed: 1 })?;
                let x_str = x.format_clean();
                let expr = match lower.as_str() {
                    "neg" => format!("-({})", x_str),
                    "inv" => format!("1 / ({})", x_str),
                    "sqrt" => format!("sqrt({})", x_str),
                    "cbrt" => format!("cbrt({})", x_str),
                    "sq" => format!("({})^2", x_str),
                    "fact" => format!("({})!", x_str),
                    "pow10" => format!("10^({})", x_str),
                    func => format!("{}({})", func, x_str),
                };
                let evaluated = evaluate_expression(&expr, angle_mode)?;
                let new_num = if let Ok(d) = evaluated.formatted.parse::<rust_decimal::Decimal>() {
                    Number::from_decimal(d)
                } else {
                    Number::from_f64(evaluated.float_value)?
                };
                self.save_snapshot();
                self.stack.pop();
                self.stack.push(new_num);
                return Ok(self.view());
            }
            // Binary operations on Y and X
            "+" | "-" | "*" | "/" | "mod" | "pow" | "root" | "ncr" | "npr" | "pct" | "pct_chg" => {
                if self.stack.len() < 2 {
                    return Err(CalcError::StackUnderflow { needed: 2 });
                }
                let x = self.stack[self.stack.len() - 1];
                let y = self.stack[self.stack.len() - 2];
                let ys = y.format_clean();
                let xs = x.format_clean();
                let expr = match lower.as_str() {
                    "+" => format!("({}) + ({})", ys, xs),
                    "-" => format!("({}) - ({})", ys, xs),
                    "*" => format!("({}) * ({})", ys, xs),
                    "/" => format!("({}) / ({})", ys, xs),
                    "mod" => format!("({}) mod ({})", ys, xs),
                    "pow" => format!("({}) ^ ({})", ys, xs),
                    "root" => format!("root({}, {})", xs, ys),
                    "ncr" => format!("ncr({}, {})", ys, xs),
                    "npr" => format!("npr({}, {})", ys, xs),
                    "pct" => format!("({}) * ({}) / 100", ys, xs),
                    "pct_chg" => format!("(({}) - ({})) / ({}) * 100", xs, ys, ys),
                    _ => unreachable!(),
                };
                let evaluated = evaluate_expression(&expr, angle_mode)?;
                let new_num = if let Ok(d) = evaluated.formatted.parse::<rust_decimal::Decimal>() {
                    Number::from_decimal(d)
                } else {
                    Number::from_f64(evaluated.float_value)?
                };
                self.save_snapshot();
                // Note: HP-style `%` keeps Y on stack so user can press `+`, whereas `%Δ` and arithmetic replace Y & X
                self.stack.pop();
                if lower != "pct" {
                    self.stack.pop();
                }
                self.stack.push(new_num);
                return Ok(self.view());
            }
            _ => Err(CalcError::UnknownFunction(op.to_string())),
        }
    }
}

use serde::{Deserialize, Serialize};

use crate::evaluator::{evaluate_statement, AngleMode, EvalContext, Number};
use crate::parser::BinaryOp;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScratchpadLine {
    pub line_number: usize,
    pub raw: String,
    pub formatted: Option<String>,
    pub fraction: Option<String>,
    pub assigned_var: Option<String>,
    pub error: Option<String>,
    pub is_comment_or_empty: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScratchpadResult {
    pub lines: Vec<ScratchpadLine>,
    pub block_sum: String,
    pub grand_total: String,
}

pub fn evaluate_scratchpad(text: &str, angle_mode: AngleMode) -> ScratchpadResult {
    let mut ctx = EvalContext::new(angle_mode);
    let mut lines_out = Vec::new();
    let mut block_values: Vec<Number> = Vec::new();
    let mut all_values: Vec<Number> = Vec::new();

    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();

        // Empty line resets block subtotal (`sum` / `total`)
        if trimmed.is_empty() {
            block_values.clear();
            lines_out.push(ScratchpadLine {
                line_number: line_no,
                raw: raw_line.to_string(),
                formatted: None,
                fraction: None,
                assigned_var: None,
                error: None,
                is_comment_or_empty: true,
            });
            continue;
        }

        if trimmed.starts_with('#') || trimmed.starts_with("//") {
            lines_out.push(ScratchpadLine {
                line_number: line_no,
                raw: raw_line.to_string(),
                formatted: None,
                fraction: None,
                assigned_var: None,
                error: None,
                is_comment_or_empty: true,
            });
            continue;
        }

        // Strip inline comment before checking special aggregate keywords
        let code_part = trimmed
            .split('#')
            .next()
            .unwrap_or(trimmed)
            .split("//")
            .next()
            .unwrap_or(trimmed)
            .trim();

        let lower_kw = code_part.to_ascii_lowercase();
        if matches!(
            lower_kw.as_str(),
            "sum" | "total" | "soma" | "subtotal" | "grand_total" | "avg" | "media" | "média"
        ) {
            let target_slice = if lower_kw == "grand_total" {
                &all_values
            } else {
                &block_values
            };
            let agg_num = if lower_kw == "avg" || lower_kw == "media" || lower_kw == "média" {
                if target_slice.is_empty() {
                    Number::from_i128(0)
                } else {
                    let s = sum_numbers(target_slice);
                    Number::from_f64(s.float / (target_slice.len() as f64))
                        .unwrap_or_else(|_| Number::from_i128(0))
                }
            } else {
                sum_numbers(target_slice)
            };

            ctx.set_var("ans", agg_num);
            ctx.set_var(&format!("line{}", line_no), agg_num);
            ctx.set_var(&format!("l{}", line_no), agg_num);

            lines_out.push(ScratchpadLine {
                line_number: line_no,
                raw: raw_line.to_string(),
                formatted: Some(agg_num.format_clean()),
                fraction: agg_num.to_fraction_string(),
                assigned_var: None,
                error: None,
                is_comment_or_empty: false,
            });
            continue;
        }

        match evaluate_statement(code_part, &mut ctx) {
            Ok(resp) => {
                if let Some(&ans_num) = ctx.variables.get("ans") {
                    ctx.set_var(&format!("line{}", line_no), ans_num);
                    ctx.set_var(&format!("l{}", line_no), ans_num);
                    block_values.push(ans_num);
                    all_values.push(ans_num);
                }
                lines_out.push(ScratchpadLine {
                    line_number: line_no,
                    raw: raw_line.to_string(),
                    formatted: Some(resp.formatted),
                    fraction: resp.fraction,
                    assigned_var: resp.assigned_var,
                    error: None,
                    is_comment_or_empty: false,
                });
            }
            Err(err) => {
                lines_out.push(ScratchpadLine {
                    line_number: line_no,
                    raw: raw_line.to_string(),
                    formatted: None,
                    fraction: None,
                    assigned_var: None,
                    error: Some(err.to_string()),
                    is_comment_or_empty: false,
                });
            }
        }
    }

    let _ = BinaryOp::Add; // keep module clean
    ScratchpadResult {
        lines: lines_out,
        block_sum: sum_numbers(&block_values).format_clean(),
        grand_total: sum_numbers(&all_values).format_clean(),
    }
}

fn sum_numbers(nums: &[Number]) -> Number {
    let mut dec_acc = Some(rust_decimal::Decimal::ZERO);
    let mut float_acc = 0.0_f64;
    for n in nums {
        float_acc += n.float;
        if let (Some(acc), Some(d)) = (dec_acc, n.dec) {
            dec_acc = acc.checked_add(d);
        } else {
            dec_acc = None;
        }
    }
    if let Some(d) = dec_acc {
        Number::from_decimal(d)
    } else {
        Number::from_f64(float_acc).unwrap_or_else(|_| Number::from_i128(0))
    }
}

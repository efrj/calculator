use serde::{Deserialize, Serialize};

use crate::evaluator::{eval_ast, AngleMode, EvalContext, Number};
use crate::lexer::CalcError;
use crate::parser::{parse_expression, Expr};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphPoint {
    pub x: f64,
    pub y: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecialPoint {
    pub kind: String, // "root", "max", "min", "y_intercept"
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphSeries {
    pub expression: String,
    pub points: Vec<GraphPoint>,
    pub derivative_points: Option<Vec<GraphPoint>>,
    pub special_points: Vec<SpecialPoint>,
    pub integral_value: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphRequest {
    pub expressions: Vec<String>,
    pub x_min: f64,
    pub x_max: f64,
    pub samples: usize,
    pub angle_mode: AngleMode,
    pub show_derivative: bool,
    pub integral_bounds: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphResponse {
    pub x_min: f64,
    pub x_max: f64,
    pub y_auto_min: f64,
    pub y_auto_max: f64,
    pub series: Vec<GraphSeries>,
}

pub fn evaluate_graph(req: &GraphRequest) -> Result<GraphResponse, CalcError> {
    if !req.x_min.is_finite() || !req.x_max.is_finite() || req.x_min >= req.x_max {
        return Err(CalcError::DomainError(
            "Intervalo inválido: x_min deve ser menor que x_max".into(),
        ));
    }
    let samples = req.samples.clamp(64, 2000);
    let span = req.x_max - req.x_min;
    let dx = span / ((samples - 1) as f64);

    let mut series_out = Vec::new();
    let mut all_valid_y: Vec<f64> = Vec::new();

    for (idx, expr_str) in req.expressions.iter().enumerate() {
        let trimmed = expr_str.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Allow user to type either `sin(x)` or `y = sin(x)` or `f(x) = x^2`
        let rhs = if let Some(eq_pos) = trimmed.find('=') {
            &trimmed[eq_pos + 1..]
        } else {
            trimmed
        };
        let ast = parse_expression(rhs)?;
        let mut ctx = EvalContext::new(req.angle_mode);

        let eval_at = |x_val: f64, ctx: &mut EvalContext| -> Option<f64> {
            let num = Number::from_f64(x_val).ok()?;
            ctx.set_var("x", num);
            let res = eval_ast(&ast, ctx).ok()?;
            if res.float.is_finite() && res.float.abs() < 1e12 {
                Some(res.float)
            } else {
                None
            }
        };

        let mut points: Vec<GraphPoint> = Vec::with_capacity(samples);
        let mut prev_y: Option<f64> = None;
        let mut prev_dy: Option<f64> = None;

        for i in 0..samples {
            let x = req.x_min + (i as f64) * dx;
            let mut y = eval_at(x, &mut ctx);

            // Asymptote / jump discontinuity detection (e.g., tan(x), 1/x, floor(x))
            if let (Some(py), Some(cy)) = (prev_y, y) {
                let dy = cy - py;
                if let Some(pdy) = prev_dy {
                    // Huge opposite-sign jump across asymptote
                    if dy.abs() > span * 4.0 && dy.signum() != pdy.signum() && (py.signum() != cy.signum()) {
                        // Insert break before current point
                        points.push(GraphPoint {
                            x: x - 0.5 * dx,
                            y: None,
                        });
                    }
                }
                prev_dy = Some(dy);
            } else {
                prev_dy = None;
            }

            if let Some(yv) = y {
                all_valid_y.push(yv);
            } else {
                y = None;
            }
            prev_y = y;
            points.push(GraphPoint { x, y });
        }

        // Compute derivative & special points & definite integral for primary curve (idx == 0) or all curves
        let derivative_points = if req.show_derivative && idx == 0 {
            let h = (dx * 0.25).max(1e-7);
            let mut dpts = Vec::with_capacity(samples);
            for i in 0..samples {
                let x = req.x_min + (i as f64) * dx;
                let d_val = match (eval_at(x - h, &mut ctx), eval_at(x + h, &mut ctx)) {
                    (Some(yl), Some(yr)) => {
                        let slope = (yr - yl) / (2.0 * h);
                        if slope.is_finite() && slope.abs() < 1e6 {
                            Some(slope)
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                dpts.push(GraphPoint { x, y: d_val });
            }
            Some(dpts)
        } else {
            None
        };

        let special_points = find_special_points(&ast, req.angle_mode, req.x_min, req.x_max, samples);

        let integral_value = if idx == 0 {
            if let Some((a, b)) = req.integral_bounds {
                simpson_integral(&ast, req.angle_mode, a, b, 200)
            } else {
                None
            }
        } else {
            None
        };

        series_out.push(GraphSeries {
            expression: trimmed.to_string(),
            points,
            derivative_points,
            special_points,
            integral_value,
        });
    }

    let (y_auto_min, y_auto_max) = compute_auto_y_bounds(&all_valid_y);

    Ok(GraphResponse {
        x_min: req.x_min,
        x_max: req.x_max,
        y_auto_min,
        y_auto_max,
        series: series_out,
    })
}

fn find_special_points(
    ast: &Expr,
    angle_mode: AngleMode,
    x_min: f64,
    x_max: f64,
    steps: usize,
) -> Vec<SpecialPoint> {
    let mut ctx = EvalContext::new(angle_mode);
    let mut specials = Vec::new();

    let mut f = |x: f64| -> Option<f64> {
        let num = Number::from_f64(x).ok()?;
        ctx.set_var("x", num);
        let v = eval_ast(ast, &ctx).ok()?.float;
        if v.is_finite() {
            Some(v)
        } else {
            None
        }
    };

    // Y-intercept f(0)
    if x_min <= 0.0 && 0.0 <= x_max {
        if let Some(y0) = f(0.0) {
            specials.push(SpecialPoint {
                kind: "y_intercept".to_string(),
                x: 0.0,
                y: clean_zero(y0),
            });
        }
    }

    let dx = (x_max - x_min) / (steps as f64);
    let mut xs = Vec::with_capacity(steps + 1);
    let mut ys = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let x = x_min + (i as f64) * dx;
        xs.push(x);
        ys.push(f(x));
    }

    // Roots via sign-change + bisection
    for i in 0..steps {
        if specials.len() > 24 {
            break;
        }
        if let (Some(y1), Some(y2)) = (ys[i], ys[i + 1]) {
            if y1.abs() < 1e-12 {
                push_unique(&mut specials, "root", clean_zero(xs[i]), 0.0);
            } else if y1.signum() != y2.signum() && (y2 - y1).abs() < (x_max - x_min) * 5.0 {
                let mut a = xs[i];
                let mut b = xs[i + 1];
                let mut fa = y1;
                let mut valid = true;
                for _ in 0..40 {
                    let mid = 0.5 * (a + b);
                    if let Some(fm) = f(mid) {
                        if fm.abs() < 1e-12 {
                            a = mid;
                            b = mid;
                            break;
                        }
                        if fa.signum() == fm.signum() {
                            a = mid;
                            fa = fm;
                        } else {
                            b = mid;
                        }
                    } else {
                        valid = false;
                        break;
                    }
                }
                let root_x = 0.5 * (a + b);
                if valid {
                    if let Some(ry) = f(root_x) {
                        if ry.abs() < 1e-3 {
                            push_unique(&mut specials, "root", clean_zero(root_x), 0.0);
                        }
                    }
                }
            }
        }
    }

    // Local extrema (3-point bracket + parabolic refinement)
    for i in 1..steps {
        if specials.len() > 36 {
            break;
        }
        if let (Some(yl), Some(yc), Some(yr)) = (ys[i - 1], ys[i], ys[i + 1]) {
            let is_max = yc > yl && yc > yr;
            let is_min = yc < yl && yc < yr;
            if is_max || is_min {
                let denom = yl - 2.0 * yc + yr;
                let offset = if denom.abs() > 1e-14 {
                    0.5 * (yl - yr) / denom
                } else {
                    0.0
                };
                let ext_x = xs[i] + offset.clamp(-1.0, 1.0) * dx;
                if let Some(ext_y) = f(ext_x) {
                    let kind = if is_max { "max" } else { "min" };
                    push_unique(&mut specials, kind, clean_zero(ext_x), clean_zero(ext_y));
                }
            }
        }
    }

    specials
}

fn push_unique(list: &mut Vec<SpecialPoint>, kind: &str, x: f64, y: f64) {
    let exists = list
        .iter()
        .any(|p| p.kind == kind && (p.x - x).abs() < 1e-4);
    if !exists {
        list.push(SpecialPoint {
            kind: kind.to_string(),
            x,
            y,
        });
    }
}

fn simpson_integral(
    ast: &Expr,
    angle_mode: AngleMode,
    a: f64,
    b: f64,
    subintervals: usize,
) -> Option<f64> {
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    if (b - a).abs() < 1e-15 {
        return Some(0.0);
    }
    let n = if subintervals.is_multiple_of(2) {
        subintervals
    } else {
        subintervals + 1
    };
    let h = (b - a) / (n as f64);
    let mut ctx = EvalContext::new(angle_mode);

    let mut eval = |x: f64| -> Option<f64> {
        ctx.set_var("x", Number::from_f64(x).ok()?);
        let v = eval_ast(ast, &ctx).ok()?.float;
        if v.is_finite() {
            Some(v)
        } else {
            None
        }
    };

    let mut sum = eval(a)? + eval(b)?;
    for i in 1..n {
        let x = a + (i as f64) * h;
        let fx = eval(x)?;
        sum += if i % 2 == 0 { 2.0 * fx } else { 4.0 * fx };
    }
    Some(clean_zero(sum * h / 3.0))
}

fn compute_auto_y_bounds(ys: &[f64]) -> (f64, f64) {
    if ys.is_empty() {
        return (-10.0, 10.0);
    }
    let mut sorted = ys.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    // Use 5th and 95th percentiles if huge spikes exist, so 1/x doesn't flatten the whole viewport
    let lo_idx = (sorted.len() * 3) / 100;
    let hi_idx = ((sorted.len() * 97) / 100).min(sorted.len() - 1);
    let mut ymin = sorted[lo_idx];
    let mut ymax = sorted[hi_idx];
    if (ymax - ymin).abs() < 1e-6 {
        ymin -= 5.0;
        ymax += 5.0;
    } else {
        let pad = (ymax - ymin) * 0.15;
        ymin -= pad;
        ymax += pad;
    }
    (ymin, ymax)
}

fn clean_zero(v: f64) -> f64 {
    if v.abs() < 1e-11 {
        0.0
    } else {
        (v * 1e8).round() / 1e8
    }
}

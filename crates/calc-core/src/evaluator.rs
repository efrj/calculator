use std::collections::HashMap;
use std::str::FromStr;

use rust_decimal::prelude::*;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::lexer::CalcError;
use crate::parser::{parse_statement, BinaryOp, Expr, PostfixOp, Stmt, UnaryOp};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AngleMode {
    #[default]
    Deg,
    Rad,
    Grad,
}

impl AngleMode {
    pub fn to_radians(self, val: f64) -> f64 {
        match self {
            AngleMode::Deg => val.to_radians(),
            AngleMode::Rad => val,
            AngleMode::Grad => val * std::f64::consts::PI / 200.0,
        }
    }

    pub fn from_radians(self, rad: f64) -> f64 {
        match self {
            AngleMode::Deg => rad.to_degrees(),
            AngleMode::Rad => rad,
            AngleMode::Grad => rad * 200.0 / std::f64::consts::PI,
        }
    }
}

/// High-precision hybrid numeric type:
/// Preserves 28-digit exact `Decimal` arithmetic whenever possible (eliminating 0.1 + 0.2 float errors),
/// while seamlessly handling huge/tiny scientific magnitudes and transcendental functions in `f64`.
#[derive(Debug, Clone, Copy)]
pub struct Number {
    pub dec: Option<Decimal>,
    pub float: f64,
}

impl Number {
    pub fn from_decimal(mut d: Decimal) -> Self {
        d = d.normalize();
        let f = d.to_f64().unwrap_or(0.0);
        Self {
            dec: Some(d),
            float: f,
        }
    }

    pub fn from_f64(f: f64) -> Result<Self, CalcError> {
        if f.is_nan() {
            return Err(CalcError::DomainError("Resultado indefinido (NaN)".into()));
        }
        if f.is_infinite() {
            return Err(CalcError::Overflow);
        }
        // Clean near-zero float noise like 1.2246467991473532e-16 -> 0 ONLY if explicitly snapped by caller;
        // otherwise try converting cleanly to Decimal if within reasonable precision range.
        let clean = if f == -0.0 { 0.0 } else { f };
        let dec = if clean.abs() < 1e20 && (clean == 0.0 || clean.abs() >= 1e-18) {
            Decimal::from_f64_retain(clean).map(|d| d.round_dp(14).normalize())
        } else {
            None
        };
        Ok(Self { dec, float: clean })
    }

    pub fn from_i128(v: i128) -> Self {
        if let Some(d) = Decimal::from_i128(v) {
            Self::from_decimal(d)
        } else {
            Self {
                dec: None,
                float: v as f64,
            }
        }
    }

    pub fn is_zero(&self) -> bool {
        if let Some(d) = self.dec {
            d.is_zero()
        } else {
            self.float == 0.0
        }
    }

    pub fn to_i64_exact(&self) -> Option<i64> {
        if let Some(d) = self.dec {
            if d.fract().is_zero() {
                return d.to_i64();
            }
            return None;
        }
        if self.float.fract() == 0.0 && self.float >= (i64::MIN as f64) && self.float <= (i64::MAX as f64) {
            Some(self.float as i64)
        } else {
            None
        }
    }

    pub fn format_clean(&self) -> String {
        if let Some(d) = self.dec {
            let norm = d.normalize();
            let s = norm.to_string();
            // Switch to scientific if very long integer/decimal
            if s.len() <= 24 {
                return if s == "-0" { "0".to_string() } else { s };
            }
        }
        let abs = self.float.abs();
        if abs == 0.0 {
            "0".to_string()
        } else if (1e-9..1e15).contains(&abs) {
            // Round to 12 significant digits to eliminate IEEE-754 representation tails
            let formatted = format!("{:.12}", self.float);
            let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
            if trimmed == "-0" {
                "0".to_string()
            } else {
                trimmed.to_string()
            }
        } else {
            format!("{:.10e}", self.float)
        }
    }

    pub fn format_scientific(&self) -> String {
        if self.is_zero() {
            return "0e0".to_string();
        }
        format!("{:.8e}", self.float)
    }

    /// Continued-fraction rational approximation `p/q` when value is close to a rational with denominator <= 100_000
    pub fn to_fraction_string(&self) -> Option<String> {
        let x = self.float;
        if !x.is_finite() || x.abs() > 1e9 {
            return None;
        }
        if x.fract() == 0.0 {
            return None; // Already an integer, fraction view not needed
        }

        let sign = if x < 0.0 { -1i64 } else { 1i64 };
        let target = x.abs();
        let max_den = 100_000i64;
        let tol = 1e-11;

        let mut h1: i64 = 1;
        let mut h2: i64 = 0;
        let mut k1: i64 = 0;
        let mut k2: i64 = 1;
        let mut b = target;

        for _ in 0..32 {
            let a = b.floor();
            if a > (i64::MAX / 2) as f64 {
                break;
            }
            let ai = a as i64;
            let h = ai.checked_mul(h1)?.checked_add(h2)?;
            let k = ai.checked_mul(k1)?.checked_add(k2)?;
            if k > max_den {
                break;
            }
            h2 = h1;
            h1 = h;
            k2 = k1;
            k1 = k;

            let approx = (h1 as f64) / (k1 as f64);
            if (approx - target).abs() <= tol * target.max(1.0) {
                if k1 > 1 {
                    let num = sign * h1;
                    if h1 > k1 {
                        let whole = num / k1;
                        let rem = (num % k1).abs();
                        return Some(format!("{}/{} ({} {}/{})", num, k1, whole, rem, k1));
                    }
                    return Some(format!("{}/{}", num, k1));
                }
                break;
            }
            let rem = b - a;
            if rem.abs() < 1e-14 {
                break;
            }
            b = 1.0 / rem;
        }
        None
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalResponse {
    pub formatted: String,
    pub float_value: f64,
    pub scientific: String,
    pub fraction: Option<String>,
    pub hex_preview: Option<String>,
    pub bin_preview: Option<String>,
    pub assigned_var: Option<String>,
}

impl EvalResponse {
    pub fn from_number(num: Number, assigned_var: Option<String>) -> Self {
        let formatted = num.format_clean();
        let scientific = num.format_scientific();
        let fraction = num.to_fraction_string();
        let (hex_preview, bin_preview) = if let Some(int_val) = num.to_i64_exact() {
            (
                Some(format!("0x{:X}", int_val as u64)),
                Some(format!("0b{:b}", int_val as u64)),
            )
        } else {
            (None, None)
        };
        Self {
            formatted,
            float_value: num.float,
            scientific,
            fraction,
            hex_preview,
            bin_preview,
            assigned_var,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EvalContext {
    pub angle_mode: AngleMode,
    pub variables: HashMap<String, Number>,
}

impl Default for EvalContext {
    fn default() -> Self {
        Self::new(AngleMode::Deg)
    }
}

impl EvalContext {
    pub fn new(angle_mode: AngleMode) -> Self {
        let mut variables = HashMap::new();
        variables.insert("ans".to_string(), Number::from_i128(0));
        Self {
            angle_mode,
            variables,
        }
    }

    pub fn set_var(&mut self, name: &str, val: Number) {
        self.variables.insert(name.to_lowercase(), val);
    }

    pub fn get_constant_or_var(&self, name: &str) -> Result<Number, CalcError> {
        let lower = name.to_lowercase();
        if let Some(v) = self.variables.get(&lower) {
            return Ok(*v);
        }
        // Check case-sensitive physics constants first (`G` gravitational vs `g` standard gravity)
        match name {
            "G" => return Number::from_f64(6.674_30e-11),
            "N_A" | "NA" => return Number::from_f64(6.022_140_76e23),
            _ => {}
        }
        match lower.as_str() {
            "pi" => Number::from_f64(std::f64::consts::PI),
            "tau" => Number::from_f64(std::f64::consts::TAU),
            "e" => Number::from_f64(std::f64::consts::E),
            "phi" => Number::from_f64(1.618_033_988_749_895),
            "c" => Ok(Number::from_i128(299_792_458)), // speed of light m/s
            "g" => Ok(Number::from_decimal(Decimal::from_str("9.80665").unwrap())),
            "h" => Number::from_f64(6.626_070_15e-34), // Planck constant
            "kb" | "k_b" => Number::from_f64(1.380_649e-23), // Boltzmann
            _ => Err(CalcError::UnknownVariable(name.to_string())),
        }
    }
}

pub fn evaluate_statement(input: &str, ctx: &mut EvalContext) -> Result<EvalResponse, CalcError> {
    let stmt = parse_statement(input)?;
    match stmt {
        Stmt::Empty => Ok(EvalResponse::from_number(Number::from_i128(0), None)),
        Stmt::Assign { name, expr } => {
            let val = eval_ast(&expr, ctx)?;
            ctx.set_var(&name, val);
            ctx.set_var("ans", val);
            Ok(EvalResponse::from_number(val, Some(name)))
        }
        Stmt::Expr(expr) => {
            let val = eval_ast(&expr, ctx)?;
            ctx.set_var("ans", val);
            Ok(EvalResponse::from_number(val, None))
        }
    }
}

pub fn evaluate_expression(input: &str, angle_mode: AngleMode) -> Result<EvalResponse, CalcError> {
    let mut ctx = EvalContext::new(angle_mode);
    evaluate_statement(input, &mut ctx)
}

pub fn eval_ast(expr: &Expr, ctx: &EvalContext) -> Result<Number, CalcError> {
    match expr {
        Expr::Number(lit) => parse_number_literal(lit),
        Expr::Variable(name) => ctx.get_constant_or_var(name),
        Expr::Unary { op, expr } => {
            let val = eval_ast(expr, ctx)?;
            match op {
                UnaryOp::Pos => Ok(val),
                UnaryOp::Neg => {
                    if let Some(d) = val.dec {
                        Ok(Number::from_decimal(-d))
                    } else {
                        Number::from_f64(-val.float)
                    }
                }
                UnaryOp::BitNot => {
                    let i = val.to_i64_exact().ok_or_else(|| {
                        CalcError::DomainError("Operador bitwise '~' requer número inteiro".into())
                    })?;
                    Ok(Number::from_i128((!i) as i128))
                }
            }
        }
        Expr::Postfix { op, expr } => {
            let val = eval_ast(expr, ctx)?;
            match op {
                PostfixOp::Percent => {
                    let hundred = Decimal::from(100);
                    if let Some(d) = val.dec {
                        Ok(Number::from_decimal(d / hundred))
                    } else {
                        Number::from_f64(val.float / 100.0)
                    }
                }
                PostfixOp::Factorial => compute_factorial(val),
            }
        }
        Expr::Binary { op, left, right } => {
            // Contextual percentage for addition/subtraction: `100 + 15%` => `100 + (100 * 15 / 100) = 115`
            if matches!(op, BinaryOp::Add | BinaryOp::Sub) {
                if let Expr::Postfix {
                    op: PostfixOp::Percent,
                    expr: pct_inner,
                } = right.as_ref()
                {
                    let base = eval_ast(left, ctx)?;
                    let pct = eval_ast(pct_inner, ctx)?;
                    let delta = eval_binary_numbers(
                        BinaryOp::Div,
                        eval_binary_numbers(BinaryOp::Mul, base, pct)?,
                        Number::from_i128(100),
                    )?;
                    return eval_binary_numbers(*op, base, delta);
                }
            }
            let l = eval_ast(left, ctx)?;
            let r = eval_ast(right, ctx)?;
            eval_binary_numbers(*op, l, r)
        }
        Expr::Call { name, args } => eval_function(name, args, ctx),
    }
}

fn parse_number_literal(lit: &str) -> Result<Number, CalcError> {
    if let Some(hex) = lit.strip_prefix("0x") {
        let v = u128::from_str_radix(hex, 16).map_err(|_| CalcError::Overflow)?;
        if v <= i128::MAX as u128 {
            return Ok(Number::from_i128(v as i128));
        }
        return Number::from_f64(v as f64);
    }
    if let Some(bin) = lit.strip_prefix("0b") {
        let v = u128::from_str_radix(bin, 2).map_err(|_| CalcError::Overflow)?;
        if v <= i128::MAX as u128 {
            return Ok(Number::from_i128(v as i128));
        }
        return Number::from_f64(v as f64);
    }
    if let Some(oct) = lit.strip_prefix("0o") {
        let v = u128::from_str_radix(oct, 8).map_err(|_| CalcError::Overflow)?;
        if v <= i128::MAX as u128 {
            return Ok(Number::from_i128(v as i128));
        }
        return Number::from_f64(v as f64);
    }

    if !lit.contains('e') && !lit.contains('E') {
        if let Ok(d) = Decimal::from_str(lit) {
            return Ok(Number::from_decimal(d));
        }
    } else if let Ok(d) = Decimal::from_scientific(lit) {
        return Ok(Number::from_decimal(d));
    }

    let f = lit
        .parse::<f64>()
        .map_err(|_| CalcError::SyntaxError(format!("Número inválido: '{}'", lit)))?;
    Number::from_f64(f)
}

fn eval_binary_numbers(op: BinaryOp, l: Number, r: Number) -> Result<Number, CalcError> {
    match op {
        BinaryOp::Add => {
            if let (Some(dl), Some(dr)) = (l.dec, r.dec) {
                if let Some(res) = dl.checked_add(dr) {
                    return Ok(Number::from_decimal(res));
                }
            }
            Number::from_f64(l.float + r.float)
        }
        BinaryOp::Sub => {
            if let (Some(dl), Some(dr)) = (l.dec, r.dec) {
                if let Some(res) = dl.checked_sub(dr) {
                    return Ok(Number::from_decimal(res));
                }
            }
            Number::from_f64(l.float - r.float)
        }
        BinaryOp::Mul => {
            if let (Some(dl), Some(dr)) = (l.dec, r.dec) {
                if let Some(res) = dl.checked_mul(dr) {
                    return Ok(Number::from_decimal(res));
                }
            }
            Number::from_f64(l.float * r.float)
        }
        BinaryOp::Div => {
            if r.is_zero() {
                return Err(CalcError::DivisionByZero);
            }
            if let (Some(dl), Some(dr)) = (l.dec, r.dec) {
                if let Some(res) = dl.checked_div(dr) {
                    return Ok(Number::from_decimal(res));
                }
            }
            Number::from_f64(l.float / r.float)
        }
        BinaryOp::Mod => {
            if r.is_zero() {
                return Err(CalcError::DivisionByZero);
            }
            if let (Some(dl), Some(dr)) = (l.dec, r.dec) {
                if let Some(res) = dl.checked_rem(dr) {
                    return Ok(Number::from_decimal(res));
                }
            }
            Number::from_f64(l.float % r.float)
        }
        BinaryOp::Pow => {
            if l.float == 0.0 && r.float < 0.0 {
                return Err(CalcError::DivisionByZero);
            }
            if l.float < 0.0 && r.float.fract() != 0.0 {
                return Err(CalcError::DomainError(
                    "Base negativa com expoente não-inteiro gera número complexo".into(),
                ));
            }
            // Exact integer power on Decimal when small exponent
            if let (Some(dl), Some(exp_i)) = (l.dec, r.to_i64_exact()) {
                if (0..=32).contains(&exp_i) {
                    let mut acc = Decimal::ONE;
                    let mut ok = true;
                    for _ in 0..exp_i {
                        if let Some(next) = acc.checked_mul(dl) {
                            acc = next;
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok {
                        return Ok(Number::from_decimal(acc));
                    }
                }
            }
            Number::from_f64(l.float.powf(r.float))
        }
        BinaryOp::NCr => compute_ncr(l, r),
        BinaryOp::NPr => compute_npr(l, r),
        BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor | BinaryOp::Shl | BinaryOp::Shr => {
            let li = l.to_i64_exact().ok_or_else(|| {
                CalcError::DomainError("Operação bitwise requer operandos inteiros".into())
            })?;
            let ri = r.to_i64_exact().ok_or_else(|| {
                CalcError::DomainError("Operação bitwise requer operandos inteiros".into())
            })?;
            let res = match op {
                BinaryOp::BitAnd => li & ri,
                BinaryOp::BitOr => li | ri,
                BinaryOp::BitXor => li ^ ri,
                BinaryOp::Shl => {
                    if !(0..64).contains(&ri) {
                        return Err(CalcError::DomainError(
                            "Shift deve estar entre 0 e 63 bits".into(),
                        ));
                    }
                    li.wrapping_shl(ri as u32)
                }
                BinaryOp::Shr => {
                    if !(0..64).contains(&ri) {
                        return Err(CalcError::DomainError(
                            "Shift deve estar entre 0 e 63 bits".into(),
                        ));
                    }
                    li.wrapping_shr(ri as u32)
                }
                _ => unreachable!(),
            };
            Ok(Number::from_i128(res as i128))
        }
    }
}

fn compute_factorial(val: Number) -> Result<Number, CalcError> {
    if let Some(n) = val.to_i64_exact() {
        if n < 0 {
            return Err(CalcError::DomainError(
                "Fatorial não é definido para inteiros negativos".into(),
            ));
        }
        if n > 170 {
            return Err(CalcError::Overflow);
        }
        if n <= 27 {
            let mut acc: i128 = 1;
            for k in 2..=(n as i128) {
                acc *= k;
            }
            return Ok(Number::from_i128(acc));
        }
        let mut acc = 1.0_f64;
        for k in 2..=n {
            acc *= k as f64;
        }
        return Number::from_f64(acc);
    }
    // Non-integer factorial via Lanczos Gamma(x + 1)
    if val.float < 0.0 && val.float.fract() == 0.0 {
        return Err(CalcError::DomainError(
            "Gamma/Fatorial possui polo em inteiros negativos".into(),
        ));
    }
    Number::from_f64(lanczos_gamma(val.float + 1.0))
}

/// Lanczos approximation for Gamma(z) supporting real numbers across the domain
pub fn lanczos_gamma(z: f64) -> f64 {
    const P: [f64; 8] = [
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if z < 0.5 {
        std::f64::consts::PI / ((std::f64::consts::PI * z).sin() * lanczos_gamma(1.0 - z))
    } else {
        let z = z - 1.0;
        let mut x = 0.999_999_999_999_809_9;
        for (i, &coeff) in P.iter().enumerate() {
            x += coeff / (z + (i as f64) + 1.0);
        }
        let t = z + (P.len() as f64) - 0.5;
        (2.0 * std::f64::consts::PI).sqrt() * t.powf(z + 0.5) * (-t).exp() * x
    }
}

fn compute_ncr(n_val: Number, r_val: Number) -> Result<Number, CalcError> {
    let n = n_val
        .to_i64_exact()
        .ok_or_else(|| CalcError::DomainError("nCr requer inteiros".into()))?;
    let r = r_val
        .to_i64_exact()
        .ok_or_else(|| CalcError::DomainError("nCr requer inteiros".into()))?;
    if n < 0 || r < 0 || r > n {
        return Err(CalcError::DomainError(
            "Para nCr é necessário 0 <= r <= n".into(),
        ));
    }
    let k = r.min(n - r);
    let mut res: i128 = 1;
    for i in 0..k {
        res = res
            .checked_mul((n - i) as i128)
            .ok_or(CalcError::Overflow)?
            / ((i + 1) as i128);
    }
    Ok(Number::from_i128(res))
}

fn compute_npr(n_val: Number, r_val: Number) -> Result<Number, CalcError> {
    let n = n_val
        .to_i64_exact()
        .ok_or_else(|| CalcError::DomainError("nPr requer inteiros".into()))?;
    let r = r_val
        .to_i64_exact()
        .ok_or_else(|| CalcError::DomainError("nPr requer inteiros".into()))?;
    if n < 0 || r < 0 || r > n {
        return Err(CalcError::DomainError(
            "Para nPr é necessário 0 <= r <= n".into(),
        ));
    }
    let mut res: i128 = 1;
    for i in 0..r {
        res = res
            .checked_mul((n - i) as i128)
            .ok_or(CalcError::Overflow)?;
    }
    Ok(Number::from_i128(res))
}

fn gcd_i64(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a
}

/// Exact trigonometry snapping to eliminate float errors like sin(180°) = 1.22e-16 or tan(90°) = 1.63e16
fn exact_sin(val: f64, mode: AngleMode) -> f64 {
    let deg = match mode {
        AngleMode::Deg => Some(val),
        AngleMode::Grad => Some(val * 0.9),
        AngleMode::Rad => {
            let ratio = val / std::f64::consts::PI;
            if (ratio * 6.0 - (ratio * 6.0).round()).abs() < 1e-12 {
                Some(ratio * 180.0)
            } else {
                None
            }
        }
    };
    if let Some(d) = deg {
        let rem = d.rem_euclid(360.0);
        if (rem - 0.0).abs() < 1e-11 || (rem - 180.0).abs() < 1e-11 || (rem - 360.0).abs() < 1e-11
        {
            return 0.0;
        }
        if (rem - 30.0).abs() < 1e-11 || (rem - 150.0).abs() < 1e-11 {
            return 0.5;
        }
        if (rem - 210.0).abs() < 1e-11 || (rem - 330.0).abs() < 1e-11 {
            return -0.5;
        }
        if (rem - 90.0).abs() < 1e-11 {
            return 1.0;
        }
        if (rem - 270.0).abs() < 1e-11 {
            return -1.0;
        }
    }
    mode.to_radians(val).sin()
}

fn exact_cos(val: f64, mode: AngleMode) -> f64 {
    let shifted = match mode {
        AngleMode::Deg => val + 90.0,
        AngleMode::Grad => val + 100.0,
        AngleMode::Rad => val + std::f64::consts::FRAC_PI_2,
    };
    exact_sin(shifted, mode)
}

fn exact_tan(val: f64, mode: AngleMode) -> Result<f64, CalcError> {
    let s = exact_sin(val, mode);
    let c = exact_cos(val, mode);
    if c.abs() < 1e-14 {
        return Err(CalcError::DomainError(
            "Tangente indefinida (assíntota vertical)".into(),
        ));
    }
    if (s.abs() - c.abs()).abs() < 1e-12 {
        return Ok(if (s > 0.0) == (c > 0.0) { 1.0 } else { -1.0 });
    }
    Ok(s / c)
}

fn require_args(func: &str, args: &[Number], expected: usize) -> Result<(), CalcError> {
    if args.len() != expected {
        return Err(CalcError::InvalidArgCount {
            func: func.to_string(),
            expected: expected.to_string(),
            got: args.len(),
        });
    }
    Ok(())
}

fn eval_function(name: &str, raw_args: &[Expr], ctx: &EvalContext) -> Result<Number, CalcError> {
    let mut args = Vec::with_capacity(raw_args.len());
    for expr in raw_args {
        args.push(eval_ast(expr, ctx)?);
    }
    let lower = name.to_ascii_lowercase();
    let mode = ctx.angle_mode;

    match lower.as_str() {
        "sin" => {
            require_args(name, &args, 1)?;
            Number::from_f64(exact_sin(args[0].float, mode))
        }
        "cos" => {
            require_args(name, &args, 1)?;
            Number::from_f64(exact_cos(args[0].float, mode))
        }
        "tan" => {
            require_args(name, &args, 1)?;
            Number::from_f64(exact_tan(args[0].float, mode)?)
        }
        "sec" => {
            require_args(name, &args, 1)?;
            let c = exact_cos(args[0].float, mode);
            if c.abs() < 1e-14 {
                return Err(CalcError::DomainError("Secante indefinida".into()));
            }
            Number::from_f64(1.0 / c)
        }
        "csc" => {
            require_args(name, &args, 1)?;
            let s = exact_sin(args[0].float, mode);
            if s.abs() < 1e-14 {
                return Err(CalcError::DomainError("Cossecante indefinida".into()));
            }
            Number::from_f64(1.0 / s)
        }
        "cot" => {
            require_args(name, &args, 1)?;
            let s = exact_sin(args[0].float, mode);
            let c = exact_cos(args[0].float, mode);
            if s.abs() < 1e-14 {
                return Err(CalcError::DomainError("Cotangente indefinida".into()));
            }
            Number::from_f64(c / s)
        }
        "asin" => {
            require_args(name, &args, 1)?;
            if args[0].float < -1.0 || args[0].float > 1.0 {
                return Err(CalcError::DomainError(
                    "asin(x) requer -1 <= x <= 1".into(),
                ));
            }
            Number::from_f64(mode.from_radians(args[0].float.asin()))
        }
        "acos" => {
            require_args(name, &args, 1)?;
            if args[0].float < -1.0 || args[0].float > 1.0 {
                return Err(CalcError::DomainError(
                    "acos(x) requer -1 <= x <= 1".into(),
                ));
            }
            Number::from_f64(mode.from_radians(args[0].float.acos()))
        }
        "atan" => {
            require_args(name, &args, 1)?;
            Number::from_f64(mode.from_radians(args[0].float.atan()))
        }
        "atan2" => {
            require_args(name, &args, 2)?;
            Number::from_f64(mode.from_radians(args[0].float.atan2(args[1].float)))
        }
        "sinh" => {
            require_args(name, &args, 1)?;
            Number::from_f64(args[0].float.sinh())
        }
        "cosh" => {
            require_args(name, &args, 1)?;
            Number::from_f64(args[0].float.cosh())
        }
        "tanh" => {
            require_args(name, &args, 1)?;
            Number::from_f64(args[0].float.tanh())
        }
        "asinh" => {
            require_args(name, &args, 1)?;
            Number::from_f64(args[0].float.asinh())
        }
        "acosh" => {
            require_args(name, &args, 1)?;
            if args[0].float < 1.0 {
                return Err(CalcError::DomainError("acosh(x) requer x >= 1".into()));
            }
            Number::from_f64(args[0].float.acosh())
        }
        "atanh" => {
            require_args(name, &args, 1)?;
            if args[0].float <= -1.0 || args[0].float >= 1.0 {
                return Err(CalcError::DomainError(
                    "atanh(x) requer -1 < x < 1".into(),
                ));
            }
            Number::from_f64(args[0].float.atanh())
        }
        "sqrt" => {
            require_args(name, &args, 1)?;
            if args[0].float < 0.0 {
                return Err(CalcError::DomainError(
                    "Raiz quadrada de número negativo".into(),
                ));
            }
            if let Some(d) = args[0].dec {
                if let Some(root) = d.sqrt() {
                    return Ok(Number::from_decimal(root));
                }
            }
            Number::from_f64(args[0].float.sqrt())
        }
        "cbrt" => {
            require_args(name, &args, 1)?;
            Number::from_f64(args[0].float.cbrt())
        }
        "root" => {
            require_args(name, &args, 2)?;
            let n = args[0].float;
            let x = args[1].float;
            if n == 0.0 {
                return Err(CalcError::DivisionByZero);
            }
            if x < 0.0 {
                if let Some(ni) = args[0].to_i64_exact() {
                    if ni % 2 != 0 {
                        return Number::from_f64(-((-x).powf(1.0 / (ni as f64))));
                    }
                }
                return Err(CalcError::DomainError(
                    "Raiz de índice par para número negativo".into(),
                ));
            }
            Number::from_f64(x.powf(1.0 / n))
        }
        "ln" => {
            require_args(name, &args, 1)?;
            if args[0].float <= 0.0 {
                return Err(CalcError::DomainError("ln(x) requer x > 0".into()));
            }
            Number::from_f64(args[0].float.ln())
        }
        "log10" => {
            require_args(name, &args, 1)?;
            if args[0].float <= 0.0 {
                return Err(CalcError::DomainError("log10(x) requer x > 0".into()));
            }
            Number::from_f64(args[0].float.log10())
        }
        "log2" => {
            require_args(name, &args, 1)?;
            if args[0].float <= 0.0 {
                return Err(CalcError::DomainError("log2(x) requer x > 0".into()));
            }
            Number::from_f64(args[0].float.log2())
        }
        "log" => {
            if args.len() == 1 {
                if args[0].float <= 0.0 {
                    return Err(CalcError::DomainError("log(x) requer x > 0".into()));
                }
                Number::from_f64(args[0].float.log10())
            } else if args.len() == 2 {
                let x = args[0].float;
                let base = args[1].float;
                if x <= 0.0 || base <= 0.0 || (base - 1.0).abs() < 1e-15 {
                    return Err(CalcError::DomainError(
                        "log(x, base) requer x > 0, base > 0 e base != 1".into(),
                    ));
                }
                Number::from_f64(x.log(base))
            } else {
                Err(CalcError::InvalidArgCount {
                    func: name.into(),
                    expected: "1 ou 2".into(),
                    got: args.len(),
                })
            }
        }
        "exp" => {
            require_args(name, &args, 1)?;
            Number::from_f64(args[0].float.exp())
        }
        "abs" => {
            require_args(name, &args, 1)?;
            if let Some(d) = args[0].dec {
                Ok(Number::from_decimal(d.abs()))
            } else {
                Number::from_f64(args[0].float.abs())
            }
        }
        "sign" => {
            require_args(name, &args, 1)?;
            if args[0].is_zero() {
                Ok(Number::from_i128(0))
            } else if args[0].float > 0.0 {
                Ok(Number::from_i128(1))
            } else {
                Ok(Number::from_i128(-1))
            }
        }
        "floor" => {
            require_args(name, &args, 1)?;
            if let Some(d) = args[0].dec {
                Ok(Number::from_decimal(d.floor()))
            } else {
                Number::from_f64(args[0].float.floor())
            }
        }
        "ceil" => {
            require_args(name, &args, 1)?;
            if let Some(d) = args[0].dec {
                Ok(Number::from_decimal(d.ceil()))
            } else {
                Number::from_f64(args[0].float.ceil())
            }
        }
        "round" => {
            if args.len() == 1 {
                if let Some(d) = args[0].dec {
                    Ok(Number::from_decimal(d.round()))
                } else {
                    Number::from_f64(args[0].float.round())
                }
            } else if args.len() == 2 {
                let places = args[1]
                    .to_i64_exact()
                    .ok_or_else(|| CalcError::DomainError("Casas decimais devem ser inteiro".into()))?;
                if (0..=28).contains(&places) {
                    if let Some(d) = args[0].dec {
                        return Ok(Number::from_decimal(d.round_dp(places as u32)));
                    }
                }
                let factor = 10_f64.powi(places as i32);
                Number::from_f64((args[0].float * factor).round() / factor)
            } else {
                Err(CalcError::InvalidArgCount {
                    func: name.into(),
                    expected: "1 ou 2".into(),
                    got: args.len(),
                })
            }
        }
        "trunc" => {
            require_args(name, &args, 1)?;
            if let Some(d) = args[0].dec {
                Ok(Number::from_decimal(d.trunc()))
            } else {
                Number::from_f64(args[0].float.trunc())
            }
        }
        "fract" => {
            require_args(name, &args, 1)?;
            if let Some(d) = args[0].dec {
                Ok(Number::from_decimal(d.fract()))
            } else {
                Number::from_f64(args[0].float.fract())
            }
        }
        "gcd" => {
            if args.len() < 2 {
                return Err(CalcError::InvalidArgCount {
                    func: name.into(),
                    expected: "2+".into(),
                    got: args.len(),
                });
            }
            let mut g = args[0]
                .to_i64_exact()
                .ok_or_else(|| CalcError::DomainError("gcd requer inteiros".into()))?;
            for a in &args[1..] {
                let v = a
                    .to_i64_exact()
                    .ok_or_else(|| CalcError::DomainError("gcd requer inteiros".into()))?;
                g = gcd_i64(g, v);
            }
            Ok(Number::from_i128(g as i128))
        }
        "lcm" => {
            if args.len() < 2 {
                return Err(CalcError::InvalidArgCount {
                    func: name.into(),
                    expected: "2+".into(),
                    got: args.len(),
                });
            }
            let mut l = args[0]
                .to_i64_exact()
                .ok_or_else(|| CalcError::DomainError("lcm requer inteiros".into()))?
                .abs();
            for a in &args[1..] {
                let v = a
                    .to_i64_exact()
                    .ok_or_else(|| CalcError::DomainError("lcm requer inteiros".into()))?
                    .abs();
                if l == 0 || v == 0 {
                    l = 0;
                } else {
                    let g = gcd_i64(l, v);
                    l = (l / g).checked_mul(v).ok_or(CalcError::Overflow)?;
                }
            }
            Ok(Number::from_i128(l as i128))
        }
        "ncr" | "comb" => {
            require_args(name, &args, 2)?;
            compute_ncr(args[0], args[1])
        }
        "npr" | "perm" => {
            require_args(name, &args, 2)?;
            compute_npr(args[0], args[1])
        }
        "fact" => {
            require_args(name, &args, 1)?;
            compute_factorial(args[0])
        }
        "gamma" => {
            require_args(name, &args, 1)?;
            Number::from_f64(lanczos_gamma(args[0].float))
        }
        "hypot" => {
            require_args(name, &args, 2)?;
            Number::from_f64(args[0].float.hypot(args[1].float))
        }
        "deg" => {
            require_args(name, &args, 1)?;
            Number::from_f64(args[0].float.to_degrees())
        }
        "rad" => {
            require_args(name, &args, 1)?;
            Number::from_f64(args[0].float.to_radians())
        }
        "clamp" => {
            require_args(name, &args, 3)?;
            Number::from_f64(args[0].float.clamp(args[1].float, args[2].float))
        }
        "min" => {
            if args.is_empty() {
                return Err(CalcError::InvalidArgCount {
                    func: name.into(),
                    expected: "1+".into(),
                    got: 0,
                });
            }
            let mut m = args[0];
            for a in &args[1..] {
                if a.float < m.float {
                    m = *a;
                }
            }
            Ok(m)
        }
        "max" => {
            if args.is_empty() {
                return Err(CalcError::InvalidArgCount {
                    func: name.into(),
                    expected: "1+".into(),
                    got: 0,
                });
            }
            let mut m = args[0];
            for a in &args[1..] {
                if a.float > m.float {
                    m = *a;
                }
            }
            Ok(m)
        }
        "sum" => {
            if args.is_empty() {
                return Ok(Number::from_i128(0));
            }
            let mut acc = args[0];
            for a in &args[1..] {
                acc = eval_binary_numbers(BinaryOp::Add, acc, *a)?;
            }
            Ok(acc)
        }
        "avg" | "mean" => {
            if args.is_empty() {
                return Err(CalcError::InvalidArgCount {
                    func: name.into(),
                    expected: "1+".into(),
                    got: 0,
                });
            }
            let mut acc = args[0];
            for a in &args[1..] {
                acc = eval_binary_numbers(BinaryOp::Add, acc, *a)?;
            }
            eval_binary_numbers(BinaryOp::Div, acc, Number::from_i128(args.len() as i128))
        }
        _ => Err(CalcError::UnknownFunction(name.to_string())),
    }
}

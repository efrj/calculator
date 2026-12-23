use serde::{Deserialize, Serialize};

use crate::lexer::CalcError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WordSize {
    #[default]
    Qword, // 64-bit
    Dword, // 32-bit
    Word,  // 16-bit
    Byte,  // 8-bit
}

impl WordSize {
    pub fn bits(self) -> u32 {
        match self {
            WordSize::Qword => 64,
            WordSize::Dword => 32,
            WordSize::Word => 16,
            WordSize::Byte => 8,
        }
    }

    pub fn mask(self) -> u64 {
        match self {
            WordSize::Qword => u64::MAX,
            WordSize::Dword => 0xFFFF_FFFF,
            WordSize::Word => 0xFFFF,
            WordSize::Byte => 0xFF,
        }
    }

    pub fn sign_bit(self) -> u64 {
        1u64 << (self.bits() - 1)
    }

    pub fn to_signed_i64(self, raw: u64) -> i64 {
        let masked = raw & self.mask();
        match self {
            WordSize::Qword => masked as i64,
            WordSize::Dword => (masked as u32 as i32) as i64,
            WordSize::Word => (masked as u16 as i16) as i64,
            WordSize::Byte => (masked as u8 as i8) as i64,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgrammerView {
    /// Stringified u64 so JavaScript never truncates integers > 2^53 - 1
    pub raw_u64: String,
    pub word_size: WordSize,
    pub signed: bool,
    pub active_dec: String,
    pub unsigned_dec: String,
    pub signed_dec: String,
    pub hex: String,
    pub hex_raw: String,
    pub oct: String,
    pub bin: String,
    /// 64 individual bits from index 0 (LSB) to index 63 (MSB)
    pub bits: Vec<u8>,
    pub popcount: u32,
    pub leading_zeros: u32,
    pub trailing_zeros: u32,
    pub ascii_preview: String,
}

pub fn format_programmer_value(val: u64, word_size: WordSize, signed: bool) -> ProgrammerView {
    let masked = val & word_size.mask();
    let unsigned_dec = masked.to_string();
    let signed_val = word_size.to_signed_i64(masked);
    let signed_dec = signed_val.to_string();
    let active_dec = if signed {
        signed_dec.clone()
    } else {
        unsigned_dec.clone()
    };

    let hex_raw = format!("{:X}", masked);
    let hex_digits = (word_size.bits() / 4) as usize;
    let hex_padded = format!("{:0width$X}", masked, width = hex_digits);
    let hex = group_from_right(&hex_padded, 4);

    let oct_raw = format!("{:o}", masked);
    let oct = group_from_right(&oct_raw, 3);

    let bin_raw = format!("{:b}", masked);
    let bin = group_from_right(&bin_raw, 4);

    let mut bits = Vec::with_capacity(64);
    for b in 0..64 {
        bits.push(((masked >> b) & 1) as u8);
    }

    let popcount = masked.count_ones();
    let total_bits = word_size.bits();
    let leading_zeros = if masked == 0 {
        total_bits
    } else {
        masked.leading_zeros().saturating_sub(64 - total_bits)
    };
    let trailing_zeros = if masked == 0 {
        total_bits
    } else {
        masked.trailing_zeros().min(total_bits)
    };

    let byte_count = (total_bits / 8) as usize;
    let be_bytes = masked.to_be_bytes();
    let slice = &be_bytes[8 - byte_count..];
    let mut ascii = String::new();
    for &b in slice {
        if (0x20..=0x7E).contains(&b) {
            ascii.push(b as char);
        } else {
            ascii.push('·');
        }
    }

    ProgrammerView {
        raw_u64: masked.to_string(),
        word_size,
        signed,
        active_dec,
        unsigned_dec,
        signed_dec,
        hex,
        hex_raw,
        oct,
        bin,
        bits,
        popcount,
        leading_zeros,
        trailing_zeros,
        ascii_preview: ascii,
    }
}

fn group_from_right(s: &str, group: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + s.len() / group + 1);
    for (idx, &ch) in chars.iter().enumerate() {
        if idx > 0 && (chars.len() - idx).is_multiple_of(group) {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

pub fn parse_programmer_int(input: &str, default_radix: u32, word_size: WordSize) -> Result<u64, CalcError> {
    let cleaned: String = input
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '_')
        .collect();
    if cleaned.is_empty() {
        return Ok(0);
    }
    let (neg, body) = if let Some(rest) = cleaned.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = cleaned.strip_prefix('+') {
        (false, rest)
    } else {
        (false, cleaned.as_str())
    };

    let (radix, digits) = if let Some(h) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        (16, h)
    } else if let Some(b) = body.strip_prefix("0b").or_else(|| body.strip_prefix("0B")) {
        (2, b)
    } else if let Some(o) = body.strip_prefix("0o").or_else(|| body.strip_prefix("0O")) {
        (8, o)
    } else if let Some(d) = body.strip_prefix("0d").or_else(|| body.strip_prefix("0D")) {
        (10, d)
    } else {
        (default_radix, body)
    };

    if ![2, 8, 10, 16].contains(&radix) {
        return Err(CalcError::DomainError(format!("Base inválida: {}", radix)));
    }

    let val = u64::from_str_radix(digits, radix).map_err(|_| {
        CalcError::SyntaxError(format!(
            "Valor '{}' inválido para a base {}",
            input.trim(),
            radix
        ))
    })?;

    let signed_adjusted = if neg { val.wrapping_neg() } else { val };
    Ok(signed_adjusted & word_size.mask())
}

pub fn toggle_programmer_bit(
    raw_u64_str: &str,
    bit_index: u32,
    word_size: WordSize,
    signed: bool,
) -> Result<ProgrammerView, CalcError> {
    if bit_index >= word_size.bits() {
        return Err(CalcError::DomainError(format!(
            "Bit {} fora do tamanho de palavra de {} bits",
            bit_index,
            word_size.bits()
        )));
    }
    let val = raw_u64_str
        .trim()
        .parse::<u64>()
        .map_err(|_| CalcError::SyntaxError("Inteiro u64 inválido".into()))?;
    let next = (val ^ (1u64 << bit_index)) & word_size.mask();
    Ok(format_programmer_value(next, word_size, signed))
}

pub fn apply_programmer_op(
    op: &str,
    lhs_raw: &str,
    rhs_raw: Option<&str>,
    word_size: WordSize,
    signed: bool,
) -> Result<ProgrammerView, CalcError> {
    let a = lhs_raw
        .trim()
        .parse::<u64>()
        .map_err(|_| CalcError::SyntaxError("Operando esquerdo inválido".into()))?
        & word_size.mask();
    let bits = word_size.bits();
    let mask = word_size.mask();

    let lower = op.to_ascii_lowercase();
    let res: u64 = match lower.as_str() {
        "not" => (!a) & mask,
        "neg" => a.wrapping_neg() & mask,
        "shl1" => (a << 1) & mask,
        "shr1" => {
            if signed {
                ((word_size.to_signed_i64(a) >> 1) as u64) & mask
            } else {
                (a >> 1) & mask
            }
        }
        "rol" => rotate_left_word(a, 1, word_size),
        "ror" => rotate_right_word(a, 1, word_size),
        "byteswap" => match word_size {
            WordSize::Qword => a.swap_bytes(),
            WordSize::Dword => (a as u32).swap_bytes() as u64,
            WordSize::Word => (a as u16).swap_bytes() as u64,
            WordSize::Byte => a,
        },
        _ => {
            let b_str = rhs_raw.ok_or_else(|| {
                CalcError::SyntaxError(format!("Operação '{}' requer segundo operando", op))
            })?;
            let b = b_str
                .trim()
                .parse::<u64>()
                .map_err(|_| CalcError::SyntaxError("Operando direito inválido".into()))?
                & mask;
            match lower.as_str() {
                "and" => a & b,
                "or" => a | b,
                "xor" => a ^ b,
                "nand" => (!(a & b)) & mask,
                "nor" => (!(a | b)) & mask,
                "shl" => {
                    let shift = (b as u32) % bits;
                    (a << shift) & mask
                }
                "shr" => {
                    let shift = (b as u32) % bits;
                    if signed {
                        ((word_size.to_signed_i64(a) >> shift) as u64) & mask
                    } else {
                        (a >> shift) & mask
                    }
                }
                "rol_n" => rotate_left_word(a, (b as u32) % bits, word_size),
                "ror_n" => rotate_right_word(a, (b as u32) % bits, word_size),
                "add" | "+" => a.wrapping_add(b) & mask,
                "sub" | "-" => a.wrapping_sub(b) & mask,
                "mul" | "*" => a.wrapping_mul(b) & mask,
                "div" | "/" => {
                    if b == 0 {
                        return Err(CalcError::DivisionByZero);
                    }
                    if signed {
                        let sa = word_size.to_signed_i64(a);
                        let sb = word_size.to_signed_i64(b);
                        (sa.wrapping_div(sb) as u64) & mask
                    } else {
                        (a / b) & mask
                    }
                }
                "mod" | "%" => {
                    if b == 0 {
                        return Err(CalcError::DivisionByZero);
                    }
                    if signed {
                        let sa = word_size.to_signed_i64(a);
                        let sb = word_size.to_signed_i64(b);
                        (sa.wrapping_rem(sb) as u64) & mask
                    } else {
                        (a % b) & mask
                    }
                }
                _ => return Err(CalcError::UnknownFunction(op.to_string())),
            }
        }
    };

    Ok(format_programmer_value(res, word_size, signed))
}

fn rotate_left_word(val: u64, shift: u32, word_size: WordSize) -> u64 {
    let bits = word_size.bits();
    let s = shift % bits;
    if s == 0 {
        return val & word_size.mask();
    }
    let v = val & word_size.mask();
    ((v << s) | (v >> (bits - s))) & word_size.mask()
}

fn rotate_right_word(val: u64, shift: u32, word_size: WordSize) -> u64 {
    let bits = word_size.bits();
    let s = shift % bits;
    if s == 0 {
        return val & word_size.mask();
    }
    let v = val & word_size.mask();
    ((v >> s) | (v << (bits - s))) & word_size.mask()
}

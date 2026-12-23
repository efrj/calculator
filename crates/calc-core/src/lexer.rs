use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalcError {
    #[error("Erro de sintaxe: {0}")]
    SyntaxError(String),
    #[error("Divisão por zero")]
    DivisionByZero,
    #[error("Domínio matemático inválido: {0}")]
    DomainError(String),
    #[error("Overflow numérico")]
    Overflow,
    #[error("Variável desconhecida: '{0}'")]
    UnknownVariable(String),
    #[error("Função desconhecida: '{0}'")]
    UnknownFunction(String),
    #[error("Número inválido de argumentos para '{func}': esperado {expected}, recebido {got}")]
    InvalidArgCount {
        func: String,
        expected: String,
        got: usize,
    },
    #[error("Pilha RPN insuficiente: necessário {needed} valor(es)")]
    StackUnderflow { needed: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Number(String),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Bang,
    LParen,
    RParen,
    Comma,
    Equals,
    BitAnd,
    BitOr,
    BitXor,
    BitNot,
    Shl,
    Shr,
}

pub fn is_known_function(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "sin"
            | "cos"
            | "tan"
            | "sec"
            | "csc"
            | "cot"
            | "asin"
            | "acos"
            | "atan"
            | "atan2"
            | "sinh"
            | "cosh"
            | "tanh"
            | "asinh"
            | "acosh"
            | "atanh"
            | "sqrt"
            | "cbrt"
            | "root"
            | "ln"
            | "log"
            | "log10"
            | "log2"
            | "exp"
            | "abs"
            | "sign"
            | "floor"
            | "ceil"
            | "round"
            | "trunc"
            | "fract"
            | "gcd"
            | "lcm"
            | "ncr"
            | "npr"
            | "comb"
            | "perm"
            | "fact"
            | "gamma"
            | "min"
            | "max"
            | "avg"
            | "mean"
            | "sum"
            | "hypot"
            | "deg"
            | "rad"
            | "clamp"
    )
}

fn is_infix_keyword(name: &str) -> Option<Token> {
    match name.to_ascii_lowercase().as_str() {
        "mod" => Some(Token::Ident("mod".to_string())),
        "ncr" => None, // allowed as function nCr(n,r) OR infix n nCr r handled in parser
        "npr" => None,
        "xor" => Some(Token::BitXor),
        "and" => Some(Token::BitAnd),
        "or" => Some(Token::BitOr),
        _ => None,
    }
}

pub fn tokenize(input: &str) -> Result<Vec<Token>, CalcError> {
    let mut raw_tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }

        // Comments (# or //) ignore rest of line
        if c == '#' || (c == '/' && i + 1 < len && chars[i + 1] == '/') {
            break;
        }

        match c {
            '+' => {
                raw_tokens.push(Token::Plus);
                i += 1;
            }
            '-' | '−' | '–' => {
                raw_tokens.push(Token::Minus);
                i += 1;
            }
            '*' => {
                if i + 1 < len && chars[i + 1] == '*' {
                    raw_tokens.push(Token::Caret);
                    i += 2;
                } else {
                    raw_tokens.push(Token::Star);
                    i += 1;
                }
            }
            '×' | '·' => {
                raw_tokens.push(Token::Star);
                i += 1;
            }
            '/' | '÷' => {
                raw_tokens.push(Token::Slash);
                i += 1;
            }
            '%' => {
                raw_tokens.push(Token::Percent);
                i += 1;
            }
            '^' => {
                raw_tokens.push(Token::Caret);
                i += 1;
            }
            '!' => {
                raw_tokens.push(Token::Bang);
                i += 1;
            }
            '(' | '[' => {
                raw_tokens.push(Token::LParen);
                i += 1;
            }
            ')' | ']' => {
                raw_tokens.push(Token::RParen);
                i += 1;
            }
            ',' | ';' => {
                raw_tokens.push(Token::Comma);
                i += 1;
            }
            '=' => {
                raw_tokens.push(Token::Equals);
                i += 1;
            }
            '&' => {
                raw_tokens.push(Token::BitAnd);
                i += 1;
            }
            '|' => {
                raw_tokens.push(Token::BitOr);
                i += 1;
            }
            '~' => {
                raw_tokens.push(Token::BitNot);
                i += 1;
            }
            '<' if i + 1 < len && chars[i + 1] == '<' => {
                raw_tokens.push(Token::Shl);
                i += 2;
            }
            '>' if i + 1 < len && chars[i + 1] == '>' => {
                raw_tokens.push(Token::Shr);
                i += 2;
            }
            '²' => {
                raw_tokens.push(Token::Caret);
                raw_tokens.push(Token::Number("2".to_string()));
                i += 1;
            }
            '³' => {
                raw_tokens.push(Token::Caret);
                raw_tokens.push(Token::Number("3".to_string()));
                i += 1;
            }
            '√' => {
                raw_tokens.push(Token::Ident("sqrt".to_string()));
                i += 1;
            }
            '∛' => {
                raw_tokens.push(Token::Ident("cbrt".to_string()));
                i += 1;
            }
            'π' => {
                raw_tokens.push(Token::Ident("pi".to_string()));
                i += 1;
            }
            'τ' => {
                raw_tokens.push(Token::Ident("tau".to_string()));
                i += 1;
            }
            'φ' => {
                raw_tokens.push(Token::Ident("phi".to_string()));
                i += 1;
            }
            c if c.is_ascii_digit() || (c == '.' && i + 1 < len && chars[i + 1].is_ascii_digit()) =>
            {
                let start = i;
                // Check hex, bin, oct prefixes: 0x, 0b, 0o
                if c == '0' && i + 1 < len {
                    let next = chars[i + 1].to_ascii_lowercase();
                    if next == 'x' {
                        i += 2;
                        let mut hex = String::from("0x");
                        while i < len && (chars[i].is_ascii_hexdigit() || chars[i] == '_') {
                            if chars[i] != '_' {
                                hex.push(chars[i]);
                            }
                            i += 1;
                        }
                        if hex.len() <= 2 {
                            return Err(CalcError::SyntaxError(
                                "Literal hexadecimal incompleto".into(),
                            ));
                        }
                        raw_tokens.push(Token::Number(hex));
                        continue;
                    } else if next == 'b' {
                        i += 2;
                        let mut bin = String::from("0b");
                        while i < len
                            && (chars[i] == '0' || chars[i] == '1' || chars[i] == '_')
                        {
                            if chars[i] != '_' {
                                bin.push(chars[i]);
                            }
                            i += 1;
                        }
                        if bin.len() <= 2 {
                            return Err(CalcError::SyntaxError(
                                "Literal binário incompleto".into(),
                            ));
                        }
                        raw_tokens.push(Token::Number(bin));
                        continue;
                    } else if next == 'o' {
                        i += 2;
                        let mut oct = String::from("0o");
                        while i < len
                            && ((chars[i] >= '0' && chars[i] <= '7') || chars[i] == '_')
                        {
                            if chars[i] != '_' {
                                oct.push(chars[i]);
                            }
                            i += 1;
                        }
                        if oct.len() <= 2 {
                            return Err(CalcError::SyntaxError(
                                "Literal octal incompleto".into(),
                            ));
                        }
                        raw_tokens.push(Token::Number(oct));
                        continue;
                    }
                }

                let mut num = String::new();
                let mut has_dot = false;
                while i < len && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == '_') {
                    if chars[i] == '.' {
                        if has_dot {
                            return Err(CalcError::SyntaxError(format!(
                                "Múltiplos pontos decimais perto de '{}'",
                                &input[start..=i]
                            )));
                        }
                        has_dot = true;
                        num.push('.');
                    } else if chars[i] != '_' {
                        num.push(chars[i]);
                    }
                    i += 1;
                }

                // Scientific notation e/E
                if i < len && (chars[i] == 'e' || chars[i] == 'E') {
                    let mut lookahead = i + 1;
                    if lookahead < len && (chars[lookahead] == '+' || chars[lookahead] == '-') {
                        lookahead += 1;
                    }
                    if lookahead < len && chars[lookahead].is_ascii_digit() {
                        num.push('e');
                        i += 1;
                        if chars[i] == '+' || chars[i] == '-' {
                            num.push(chars[i]);
                            i += 1;
                        }
                        while i < len && (chars[i].is_ascii_digit() || chars[i] == '_') {
                            if chars[i] != '_' {
                                num.push(chars[i]);
                            }
                            i += 1;
                        }
                    }
                }

                if num.starts_with('.') {
                    num.insert(0, '0');
                }
                raw_tokens.push(Token::Number(num));
            }
            c if c.is_alphabetic() || c == '_' => {
                let mut ident = String::new();
                while i < len && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    ident.push(chars[i]);
                    i += 1;
                }
                if let Some(kw_tok) = is_infix_keyword(&ident) {
                    raw_tokens.push(kw_tok);
                } else {
                    raw_tokens.push(Token::Ident(ident));
                }
            }
            other => {
                return Err(CalcError::SyntaxError(format!(
                    "Caractere inesperado: '{}'",
                    other
                )));
            }
        }
    }

    Ok(insert_implicit_multiplication(raw_tokens))
}

fn is_infix_word(ident: &str) -> bool {
    matches!(
        ident.to_ascii_lowercase().as_str(),
        "mod" | "ncr" | "npr"
    )
}

fn insert_implicit_multiplication(tokens: Vec<Token>) -> Vec<Token> {
    let mut out = Vec::with_capacity(tokens.len() + 4);
    for idx in 0..tokens.len() {
        let curr = &tokens[idx];

        // Support prefix `√9` -> `sqrt(9)` when `sqrt` is followed directly by a Number or Ident (not LParen)
        if let Token::Ident(name) = curr {
            if (name == "sqrt" || name == "cbrt")
                && idx + 1 < tokens.len()
                && !matches!(tokens[idx + 1], Token::LParen)
            {
                // Handled in parser unary-like prefix or keep clean:
            }
        }

        if let Some(prev) = out.last() {
            let needs_mul = match (prev, curr) {
                // 2pi, 2sin(x), 2(3+4)
                (Token::Number(_), Token::Ident(id)) if !is_infix_word(id) => true,
                (Token::Number(_), Token::LParen) => true,
                // (2+3)(4+5), (2+3)4, (2+3)pi
                (Token::RParen, Token::LParen) => true,
                (Token::RParen, Token::Number(_)) => true,
                (Token::RParen, Token::Ident(id)) if !is_infix_word(id) => true,
                // 5!2, 5!(3), 50%(200)
                (Token::Bang, Token::Number(_)) => true,
                (Token::Bang, Token::LParen) => true,
                (Token::Bang, Token::Ident(id)) if !is_infix_word(id) => true,
                (Token::Percent, Token::LParen) => true,
                (Token::Percent, Token::Number(_)) => true,
                // pi(2), x(y+1) — ONLY when prev ident is NOT a known function and NOT an infix operator!
                (Token::Ident(prev_id), Token::LParen)
                    if !is_known_function(prev_id) && !is_infix_word(prev_id) =>
                {
                    true
                }
                // pi e (constant followed by function/ident, unless either is infix word or prev is sqrt/cbrt prefix)
                (Token::Ident(prev_id), Token::Ident(curr_id))
                    if !is_infix_word(prev_id)
                        && !is_infix_word(curr_id)
                        && prev_id != "sqrt"
                        && prev_id != "cbrt" =>
                {
                    true
                }
                _ => false,
            };
            if needs_mul {
                out.push(Token::Star);
            }
        }
        out.push(curr.clone());
    }
    out
}

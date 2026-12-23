use crate::lexer::{is_known_function, tokenize, CalcError, Token};

#[derive(Debug, Clone, PartialEq)]
pub enum UnaryOp {
    Pos,
    Neg,
    BitNot,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PostfixOp {
    Factorial,
    Percent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    NCr,
    NPr,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number(String),
    Variable(String),
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Postfix {
        op: PostfixOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Call {
        name: String,
        args: Vec<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Assign { name: String, expr: Expr },
    Expr(Expr),
    Empty,
}

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let t = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(t)
        } else {
            None
        }
    }

    pub fn parse_stmt(&mut self) -> Result<Stmt, CalcError> {
        if self.tokens.is_empty() {
            return Ok(Stmt::Empty);
        }
        // Check variable assignment: `ident = expr`
        if self.tokens.len() >= 3 {
            if let (Some(Token::Ident(name)), Some(Token::Equals)) =
                (self.tokens.first(), self.tokens.get(1))
            {
                let var_name = name.clone();
                if is_known_function(&var_name) {
                    return Err(CalcError::SyntaxError(format!(
                        "Não é possível sobrescrever a função '{}'",
                        var_name
                    )));
                }
                self.pos = 2;
                let expr = self.parse_expr()?;
                if let Some(rem) = self.peek() {
                    return Err(CalcError::SyntaxError(format!(
                        "Token inesperado após expressão: {:?}",
                        rem
                    )));
                }
                return Ok(Stmt::Assign {
                    name: var_name,
                    expr,
                });
            }
        }

        let expr = self.parse_expr()?;
        // Ignore trailing `=` if user typed `2 + 2 =`
        if matches!(self.peek(), Some(Token::Equals)) {
            self.next();
        }
        if let Some(rem) = self.peek() {
            return Err(CalcError::SyntaxError(format!(
                "Token inesperado: {:?}",
                rem
            )));
        }
        Ok(Stmt::Expr(expr))
    }

    pub fn parse_expr(&mut self) -> Result<Expr, CalcError> {
        self.parse_bit_or()
    }

    fn parse_bit_or(&mut self) -> Result<Expr, CalcError> {
        let mut node = self.parse_bit_xor()?;
        while matches!(self.peek(), Some(Token::BitOr)) {
            self.next();
            let right = self.parse_bit_xor()?;
            node = Expr::Binary {
                op: BinaryOp::BitOr,
                left: Box::new(node),
                right: Box::new(right),
            };
        }
        Ok(node)
    }

    fn parse_bit_xor(&mut self) -> Result<Expr, CalcError> {
        let mut node = self.parse_bit_and()?;
        while matches!(self.peek(), Some(Token::BitXor)) {
            self.next();
            let right = self.parse_bit_and()?;
            node = Expr::Binary {
                op: BinaryOp::BitXor,
                left: Box::new(node),
                right: Box::new(right),
            };
        }
        Ok(node)
    }

    fn parse_bit_and(&mut self) -> Result<Expr, CalcError> {
        let mut node = self.parse_shift()?;
        while matches!(self.peek(), Some(Token::BitAnd)) {
            self.next();
            let right = self.parse_shift()?;
            node = Expr::Binary {
                op: BinaryOp::BitAnd,
                left: Box::new(node),
                right: Box::new(right),
            };
        }
        Ok(node)
    }

    fn parse_shift(&mut self) -> Result<Expr, CalcError> {
        let mut node = self.parse_comb()?;
        while let Some(tok) = self.peek() {
            let op = match tok {
                Token::Shl => BinaryOp::Shl,
                Token::Shr => BinaryOp::Shr,
                _ => break,
            };
            self.next();
            let right = self.parse_comb()?;
            node = Expr::Binary {
                op,
                left: Box::new(node),
                right: Box::new(right),
            };
        }
        Ok(node)
    }

    fn parse_comb(&mut self) -> Result<Expr, CalcError> {
        let mut node = self.parse_add_sub()?;
        while let Some(Token::Ident(id)) = self.peek() {
            let op = match id.to_ascii_lowercase().as_str() {
                "ncr" => BinaryOp::NCr,
                "npr" => BinaryOp::NPr,
                _ => break,
            };
            self.next();
            let right = self.parse_add_sub()?;
            node = Expr::Binary {
                op,
                left: Box::new(node),
                right: Box::new(right),
            };
        }
        Ok(node)
    }

    fn parse_add_sub(&mut self) -> Result<Expr, CalcError> {
        let mut node = self.parse_mul_div()?;
        while let Some(tok) = self.peek() {
            let op = match tok {
                Token::Plus => BinaryOp::Add,
                Token::Minus => BinaryOp::Sub,
                _ => break,
            };
            self.next();
            let right = self.parse_mul_div()?;
            node = Expr::Binary {
                op,
                left: Box::new(node),
                right: Box::new(right),
            };
        }
        Ok(node)
    }

    fn parse_mul_div(&mut self) -> Result<Expr, CalcError> {
        let mut node = self.parse_unary()?;
        while let Some(tok) = self.peek() {
            let op = match tok {
                Token::Star => BinaryOp::Mul,
                Token::Slash => BinaryOp::Div,
                Token::Ident(id) if id.eq_ignore_ascii_case("mod") => BinaryOp::Mod,
                _ => break,
            };
            self.next();
            let right = self.parse_unary()?;
            node = Expr::Binary {
                op,
                left: Box::new(node),
                right: Box::new(right),
            };
        }
        Ok(node)
    }

    // Standard math precedence: `-2^2 = -(2^2) = -4`, while `2^-3 = 2^(-3) = 0.125`!
    // Putting unary above mul/div and handling unary inside power's exponent gives exact mathematical precedence!
    fn parse_unary(&mut self) -> Result<Expr, CalcError> {
        match self.peek() {
            Some(Token::Plus) => {
                self.next();
                let expr = self.parse_unary()?;
                Ok(Expr::Unary {
                    op: UnaryOp::Pos,
                    expr: Box::new(expr),
                })
            }
            Some(Token::Minus) => {
                self.next();
                let expr = self.parse_unary()?;
                Ok(Expr::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(expr),
                })
            }
            Some(Token::BitNot) => {
                self.next();
                let expr = self.parse_unary()?;
                Ok(Expr::Unary {
                    op: UnaryOp::BitNot,
                    expr: Box::new(expr),
                })
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<Expr, CalcError> {
        let base = self.parse_postfix()?;
        if matches!(self.peek(), Some(Token::Caret)) {
            self.next();
            // Right-associative and allows unary sign in exponent (`2^-3`)
            let exponent = self.parse_unary()?;
            Ok(Expr::Binary {
                op: BinaryOp::Pow,
                left: Box::new(base),
                right: Box::new(exponent),
            })
        } else {
            Ok(base)
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, CalcError> {
        let mut node = self.parse_primary()?;
        loop {
            match self.peek() {
                Some(Token::Bang) => {
                    self.next();
                    node = Expr::Postfix {
                        op: PostfixOp::Factorial,
                        expr: Box::new(node),
                    };
                }
                Some(Token::Percent) => {
                    self.next();
                    node = Expr::Postfix {
                        op: PostfixOp::Percent,
                        expr: Box::new(node),
                    };
                }
                _ => break,
            }
        }
        Ok(node)
    }

    fn parse_primary(&mut self) -> Result<Expr, CalcError> {
        match self.next() {
            Some(Token::Number(n)) => Ok(Expr::Number(n)),
            Some(Token::LParen) => {
                let inner = self.parse_expr()?;
                // Auto-close unmatched trailing paren for live preview ergonomics, or consume RParen
                if matches!(self.peek(), Some(Token::RParen)) {
                    self.next();
                }
                Ok(inner)
            }
            Some(Token::Ident(name)) => {
                if matches!(self.peek(), Some(Token::LParen)) {
                    self.next(); // consume '('
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Token::RParen) | None) {
                        loop {
                            args.push(self.parse_expr()?);
                            if matches!(self.peek(), Some(Token::Comma)) {
                                self.next();
                            } else {
                                break;
                            }
                        }
                    }
                    if matches!(self.peek(), Some(Token::RParen)) {
                        self.next();
                    }
                    Ok(Expr::Call { name, args })
                } else if (name == "sqrt" || name == "cbrt") && self.peek().is_some() {
                    // Support prefix `√9` or `√(16)` without parens
                    let arg = self.parse_power()?;
                    Ok(Expr::Call {
                        name,
                        args: vec![arg],
                    })
                } else {
                    Ok(Expr::Variable(name))
                }
            }
            Some(other) => Err(CalcError::SyntaxError(format!(
                "Expressão inesperada perto de {:?}",
                other
            ))),
            None => Err(CalcError::SyntaxError("Expressão incompleta".into())),
        }
    }
}

pub fn parse_expression(input: &str) -> Result<Expr, CalcError> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return Err(CalcError::SyntaxError("Expressão vazia".into()));
    }
    let mut parser = Parser::new(tokens);
    let expr = parser.parse_expr()?;
    if matches!(parser.peek(), Some(Token::Equals)) {
        parser.next();
    }
    if let Some(rem) = parser.peek() {
        return Err(CalcError::SyntaxError(format!(
            "Token inesperado: {:?}",
            rem
        )));
    }
    Ok(expr)
}

pub fn parse_statement(input: &str) -> Result<Stmt, CalcError> {
    let tokens = tokenize(input)?;
    let mut parser = Parser::new(tokens);
    parser.parse_stmt()
}

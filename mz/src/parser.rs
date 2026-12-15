//! Analisador sintático (descida recursiva): tokens -> AST.
use crate::ast::*;
use crate::lexer::{Tok, Token};
use crate::Error;

type R<T> = Result<T, Error>;

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
}

fn op_at(level: u8, t: &Tok) -> Option<BinOp> {
    Some(match (level, t) {
        (0, Tok::Or) => BinOp::Or,
        (1, Tok::And) => BinOp::And,
        (2, Tok::Eq) => BinOp::Eq,
        (2, Tok::Ne) => BinOp::Ne,
        (3, Tok::Lt) => BinOp::Lt,
        (3, Tok::Le) => BinOp::Le,
        (3, Tok::Gt) => BinOp::Gt,
        (3, Tok::Ge) => BinOp::Ge,
        (4, Tok::Plus) => BinOp::Add,
        (4, Tok::Minus) => BinOp::Sub,
        (5, Tok::Star) => BinOp::Mul,
        (5, Tok::Slash) => BinOp::Div,
        (5, Tok::Percent) => BinOp::Mod,
        _ => return None,
    })
}

impl Parser {
    pub fn new(toks: Vec<Token>) -> Self {
        Parser { toks, pos: 0 }
    }

    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
    }

    fn line(&self) -> usize {
        self.toks[self.pos].line
    }

    fn advance(&mut self) -> Tok {
        let t = self.toks[self.pos].tok.clone();
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
        t
    }

    fn check(&self, t: &Tok) -> bool {
        self.peek() == t
    }

    fn eat(&mut self, t: &Tok) -> bool {
        if self.check(t) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, t: Tok) -> R<()> {
        if self.eat(&t) {
            return Ok(());
        }
        // Para ';' em falta, aponta para a linha do token anterior.
        let line = if t == Tok::Semi && self.pos > 0 { self.toks[self.pos - 1].line } else { self.line() };
        Err(Error { line, msg: format!("esperado {}, encontrado {}", t, self.peek()) })
    }

    fn ident(&mut self) -> R<String> {
        match self.peek().clone() {
            Tok::Ident(s) => {
                self.advance();
                Ok(s)
            }
            other => Err(Error { line: self.line(), msg: format!("esperado um nome, encontrado {}", other) }),
        }
    }

    pub fn program(&mut self) -> R<Vec<Func>> {
        let mut fns = Vec::new();
        while !self.check(&Tok::Eof) {
            fns.push(self.func()?);
        }
        Ok(fns)
    }

    fn func(&mut self) -> R<Func> {
        let line = self.line();
        let native = self.eat(&Tok::Extern);
        if !self.check(&Tok::Fn) {
            return Err(Error {
                line,
                msg: format!("esperado 'fn' (só funções no nível de topo), encontrado {}", self.peek()),
            });
        }
        self.advance();
        let name = self.ident()?;
        self.expect(Tok::LParen)?;
        let mut params = Vec::new();
        while !self.check(&Tok::RParen) {
            let p = self.ident()?;
            self.expect(Tok::Colon)?;
            let t = self.ty()?;
            params.push((p, t));
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(Tok::RParen)?;
        let ret = if self.eat(&Tok::Arrow) { self.ty()? } else { Type::Void };
        if native {
            // extern fn: só a assinatura; o corpo está em nativo.rs (Rust)
            self.expect(Tok::Semi)?;
            return Ok(Func { name, params, ret, body: Vec::new(), line, native });
        }
        let body = self.block()?;
        Ok(Func { name, params, ret, body, line, native })
    }

    fn ty(&mut self) -> R<Type> {
        if self.eat(&Tok::LBracket) {
            let inner = self.ty()?;
            self.expect(Tok::RBracket)?;
            return Ok(Type::Array(Box::new(inner)));
        }
        let line = self.line();
        let name = self.ident()?;
        Ok(match name.as_str() {
            "int" | "inteiro" => Type::Int,
            "float" | "real" => Type::Float,
            "bool" | "logico" | "lógico" => Type::Bool,
            "str" | "texto" => Type::Str,
            "void" | "vazio" => Type::Void,
            _ => return Err(Error { line, msg: format!("tipo desconhecido '{}'", name) }),
        })
    }

    fn block(&mut self) -> R<Vec<Stmt>> {
        self.expect(Tok::LBrace)?;
        let mut stmts = Vec::new();
        while !self.check(&Tok::RBrace) && !self.check(&Tok::Eof) {
            stmts.push(self.stmt()?);
        }
        self.expect(Tok::RBrace)?;
        Ok(stmts)
    }

    fn stmt(&mut self) -> R<Stmt> {
        let line = self.line();
        match self.peek() {
            Tok::Let => {
                self.advance();
                let mutable = self.eat(&Tok::Mut);
                let name = self.ident()?;
                let ty = if self.eat(&Tok::Colon) { Some(self.ty()?) } else { None };
                self.expect(Tok::Assign)?;
                let init = self.expr()?;
                self.expect(Tok::Semi)?;
                Ok(Stmt::Let { name, mutable, ty, init, line })
            }
            Tok::If => self.if_stmt(),
            Tok::While => {
                self.advance();
                let cond = self.expr()?;
                let body = self.block()?;
                Ok(Stmt::While { cond, body })
            }
            Tok::For => {
                self.advance();
                let var = self.ident()?;
                self.expect(Tok::In)?;
                let start = self.expr()?;
                self.expect(Tok::DotDot)?;
                let end = self.expr()?;
                let body = self.block()?;
                Ok(Stmt::For { var, start, end, body, line })
            }
            Tok::Return => {
                self.advance();
                if self.eat(&Tok::Semi) {
                    return Ok(Stmt::Return { value: None, line });
                }
                let e = self.expr()?;
                self.expect(Tok::Semi)?;
                Ok(Stmt::Return { value: Some(e), line })
            }
            Tok::Break => {
                self.advance();
                self.expect(Tok::Semi)?;
                Ok(Stmt::Break(line))
            }
            Tok::Continue => {
                self.advance();
                self.expect(Tok::Semi)?;
                Ok(Stmt::Continue(line))
            }
            _ => {
                let e = self.expr()?;
                let op = match self.peek() {
                    Tok::Assign => None,
                    Tok::PlusEq => Some(BinOp::Add),
                    Tok::MinusEq => Some(BinOp::Sub),
                    Tok::StarEq => Some(BinOp::Mul),
                    Tok::SlashEq => Some(BinOp::Div),
                    _ => {
                        self.expect(Tok::Semi)?;
                        return Ok(Stmt::Expr(e));
                    }
                };
                self.advance();
                if !matches!(e.kind, ExprKind::Var(_) | ExprKind::Index(..)) {
                    return Err(Error { line, msg: "lado esquerdo da atribuição inválido".into() });
                }
                let v = self.expr()?;
                self.expect(Tok::Semi)?;
                let value = match op {
                    Some(op) => Expr { kind: ExprKind::Binary(op, Box::new(e.clone()), Box::new(v)), line },
                    None => v,
                };
                Ok(Stmt::Assign { target: e, value, line })
            }
        }
    }

    fn if_stmt(&mut self) -> R<Stmt> {
        self.advance(); // if
        let cond = self.expr()?;
        let then = self.block()?;
        let els = if self.eat(&Tok::Else) {
            if self.check(&Tok::If) {
                Some(vec![self.if_stmt()?])
            } else {
                Some(self.block()?)
            }
        } else {
            None
        };
        Ok(Stmt::If { cond, then, els })
    }

    pub fn expr(&mut self) -> R<Expr> {
        self.binary(0)
    }

    fn binary(&mut self, level: u8) -> R<Expr> {
        if level > 5 {
            return self.unary();
        }
        let mut left = self.binary(level + 1)?;
        while let Some(op) = op_at(level, self.peek()) {
            let line = self.line();
            self.advance();
            let right = self.binary(level + 1)?;
            left = Expr { kind: ExprKind::Binary(op, Box::new(left), Box::new(right)), line };
        }
        Ok(left)
    }

    fn unary(&mut self) -> R<Expr> {
        let line = self.line();
        let op = match self.peek() {
            Tok::Minus => UnOp::Neg,
            Tok::Not => UnOp::Not,
            _ => return self.postfix(),
        };
        self.advance();
        let e = self.unary()?;
        Ok(Expr { kind: ExprKind::Unary(op, Box::new(e)), line })
    }

    fn postfix(&mut self) -> R<Expr> {
        let mut e = self.primary()?;
        while self.check(&Tok::LBracket) {
            let line = self.line();
            self.advance();
            let idx = self.expr()?;
            self.expect(Tok::RBracket)?;
            e = Expr { kind: ExprKind::Index(Box::new(e), Box::new(idx)), line };
        }
        Ok(e)
    }

    fn primary(&mut self) -> R<Expr> {
        let line = self.line();
        let kind = match self.advance() {
            Tok::Int(v) => ExprKind::Int(v),
            Tok::Float(v) => ExprKind::Float(v),
            Tok::Str(s) => ExprKind::Str(s),
            Tok::True => ExprKind::Bool(true),
            Tok::False => ExprKind::Bool(false),
            Tok::Ident(name) => {
                if self.eat(&Tok::LParen) {
                    ExprKind::Call(name, self.list(Tok::RParen)?)
                } else {
                    ExprKind::Var(name)
                }
            }
            Tok::LParen => {
                let e = self.expr()?;
                self.expect(Tok::RParen)?;
                return Ok(e);
            }
            Tok::LBracket => ExprKind::Array(self.list(Tok::RBracket)?),
            other => return Err(Error { line, msg: format!("esperada uma expressão, encontrado {}", other) }),
        };
        Ok(Expr { kind, line })
    }

    /// Lista separada por vírgulas até `close` (aceita vírgula final).
    fn list(&mut self, close: Tok) -> R<Vec<Expr>> {
        let mut v = Vec::new();
        while !self.check(&close) {
            v.push(self.expr()?);
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(close)?;
        Ok(v)
    }
}

//! Modo nativo: traduz um programa MZ (já verificado pelo compilador) para
//! código Rust, que depois é compilado pelo `cargo` com otimizações máximas.
use crate::ast::*;
use crate::compiler::Builtin;
use std::collections::HashMap;
use std::fmt::Write;

pub const RUNTIME: &str = include_str!("../runtime/mz_rt.rs");

struct Sig {
    params: Vec<Type>,
    ret: Type,
    native: bool,
}

struct Gen {
    sigs: HashMap<String, Sig>,
    scopes: Vec<HashMap<String, Type>>,
    out: String,
    depth: usize,
    /// tipo de retorno da função atual
    ret: Type,
    /// verificar estouro de inteiros (false = como Rust em release)
    checks: bool,
}

pub fn rust_ty(t: &Type) -> String {
    match t {
        Type::Int => "i64".into(),
        Type::Float => "f64".into(),
        Type::Bool => "bool".into(),
        Type::Str => "mz::Txt".into(),
        Type::Void => "()".into(),
        Type::Array(t) => format!("mz::Arr<{}>", rust_ty(t)),
    }
}

/// Tipo Rust esperado numa função de `nativo.rs`.
pub fn native_param_ty(t: &Type) -> String {
    match t {
        Type::Str => "&str".into(),
        Type::Array(t) => format!("&[{}]", rust_ty(t)),
        t => rust_ty(t),
    }
}

pub fn native_ret_ty(t: &Type) -> String {
    match t {
        Type::Str => "String".into(),
        Type::Array(t) => format!("Vec<{}>", rust_ty(t)),
        t => rust_ty(t),
    }
}

/// Assinatura Rust que o utilizador deve escrever em `nativo.rs`.
pub fn native_signature(f: &Func) -> String {
    let params: Vec<String> = f.params.iter().map(|(n, t)| format!("{}: {}", n, native_param_ty(t))).collect();
    let ret = if f.ret == Type::Void { String::new() } else { format!(" -> {}", native_ret_ty(&f.ret)) };
    format!("pub fn {}({}){}", f.name, params.join(", "), ret)
}

fn is_copy(t: &Type) -> bool {
    matches!(t, Type::Int | Type::Float | Type::Bool | Type::Void)
}

pub fn generate(funcs: &[Func], checks: bool) -> String {
    let mut g = Gen { sigs: HashMap::new(), scopes: Vec::new(), out: String::new(), depth: 0, ret: Type::Void, checks };
    for f in funcs {
        g.sigs.insert(
            f.name.clone(),
            Sig { params: f.params.iter().map(|p| p.1.clone()).collect(), ret: f.ret.clone(), native: f.native },
        );
    }
    let has_native = funcs.iter().any(|f| f.native);
    g.out.push_str("// Gerado automaticamente pelo compilador MZ — não edite.\n");
    g.out.push_str("#![allow(warnings, unused, unreachable_code)]\n");
    g.out.push_str("mod mz_rt;\nuse mz_rt as mz;\n");
    if has_native {
        g.out.push_str("mod nativo;\n");
    }
    g.out.push_str("\nfn main() {\n    mz::iniciar(f_main);\n}\n");
    for f in funcs.iter().filter(|f| !f.native) {
        g.func(f);
    }
    g.out
}

impl Gen {
    fn line(&mut self, s: &str) {
        for _ in 0..self.depth {
            self.out.push_str("    ");
        }
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn lookup(&self, name: &str) -> Type {
        for s in self.scopes.iter().rev() {
            if let Some(t) = s.get(name) {
                return t.clone();
            }
        }
        unreachable!("variável {} (o compilador já verificou)", name)
    }

    fn declare(&mut self, name: &str, t: Type) {
        self.scopes.last_mut().unwrap().insert(name.to_string(), t);
    }

    fn func(&mut self, f: &Func) {
        self.scopes = vec![HashMap::new()];
        self.ret = f.ret.clone();
        let params: Vec<String> = f.params.iter().map(|(n, t)| format!("v_{}: {}", n, rust_ty(t))).collect();
        for (n, t) in &f.params {
            self.declare(n, t.clone());
        }
        let ret = if f.ret == Type::Void { String::new() } else { format!(" -> {}", rust_ty(&f.ret)) };
        let _ = write!(self.out, "\nfn f_{}({}){} {{\n", f.name, params.join(", "), ret);
        self.depth = 1;
        self.block_body(&f.body);
        if f.ret != Type::Void {
            self.line("unreachable!()");
        }
        self.depth = 0;
        self.out.push_str("}\n");
    }

    fn block_body(&mut self, stmts: &[Stmt]) {
        self.scopes.push(HashMap::new());
        for s in stmts {
            self.stmt(s);
        }
        self.scopes.pop();
    }

    fn block(&mut self, head: &str, stmts: &[Stmt]) {
        self.line(&format!("{} {{", head));
        self.depth += 1;
        self.block_body(stmts);
        self.depth -= 1;
        self.line("}");
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Let { name, ty, init, .. } => {
                let (code, t) = self.expr(init, ty.as_ref());
                let l = format!("let mut v_{}: {} = {};", name, rust_ty(&t), code);
                self.line(&l);
                self.declare(name, t);
            }
            Stmt::Assign { target, value, line } => match &target.kind {
                ExprKind::Var(name) => {
                    let t = self.lookup(name);
                    let (code, _) = self.expr(value, Some(&t));
                    self.line(&format!("v_{} = {};", name, code));
                }
                ExprKind::Index(base, idx) => {
                    let (b, bt) = self.place(base);
                    let inner = match bt {
                        Type::Array(t) => *t,
                        _ => unreachable!(),
                    };
                    let (i, _) = self.expr(idx, None);
                    let (v, _) = self.expr(value, Some(&inner));
                    self.line(&format!("mz::set(&{}, {}, {}, {});", b, i, v, line));
                }
                _ => unreachable!(),
            },
            Stmt::Expr(e) => {
                let (code, _) = self.expr(e, None);
                self.line(&format!("let _ = {};", code));
            }
            Stmt::If { cond, then, els } => {
                let (c, _) = self.expr(cond, None);
                self.block(&format!("if {}", c), then);
                if let Some(els) = els {
                    // "} else {" na mesma linha
                    self.out.truncate(self.out.trim_end().len());
                    self.out.push_str(" else {\n");
                    self.depth += 1;
                    self.block_body(els);
                    self.depth -= 1;
                    self.line("}");
                }
            }
            Stmt::While { cond, body } => {
                let (c, _) = self.expr(cond, None);
                self.block(&format!("while {}", c), body);
            }
            Stmt::For { var, start, end, body, .. } => {
                let (a, _) = self.expr(start, None);
                let (b, _) = self.expr(end, None);
                self.scopes.push(HashMap::new());
                self.declare(var, Type::Int);
                self.block(&format!("for v_{} in ({})..({})", var, a, b), body);
                self.scopes.pop();
            }
            Stmt::Return { value: Some(e), .. } => {
                let ret = self.ret.clone();
                let (c, _) = self.expr(e, Some(&ret));
                self.line(&format!("return {};", c));
            }
            Stmt::Return { value: None, .. } => self.line("return;"),
            Stmt::Break(_) => self.line("break;"),
            Stmt::Continue(_) => self.line("continue;"),
        }
    }

    /// Expressão usada por referência (sem clonar variáveis).
    fn place(&mut self, e: &Expr) -> (String, Type) {
        if let ExprKind::Var(name) = &e.kind {
            return (format!("v_{}", name), self.lookup(name));
        }
        let (c, t) = self.expr(e, None);
        (format!("({})", c), t)
    }

    fn expr(&mut self, e: &Expr, expect: Option<&Type>) -> (String, Type) {
        let l = e.line;
        match &e.kind {
            ExprKind::Int(v) => (format!("{}i64", v), Type::Int),
            ExprKind::Float(v) => (format!("{:?}f64", v), Type::Float),
            ExprKind::Bool(v) => (v.to_string(), Type::Bool),
            ExprKind::Str(s) => (format!("mz::txt({:?})", s), Type::Str),
            ExprKind::Var(name) => {
                let t = self.lookup(name);
                let code = if is_copy(&t) { format!("v_{}", name) } else { format!("v_{}.clone()", name) };
                (code, t)
            }
            ExprKind::Array(items) => {
                let hint = match expect {
                    Some(Type::Array(t)) => Some((**t).clone()),
                    _ => None,
                };
                let mut codes = Vec::new();
                let mut inner = hint.clone();
                for it in items {
                    let (c, t) = self.expr(it, inner.as_ref().or(hint.as_ref()));
                    if inner.is_none() {
                        inner = Some(t);
                    }
                    codes.push(c);
                }
                let inner = inner.expect("tipo do array verificado pelo compilador");
                (format!("mz::arr::<{}>(vec![{}])", rust_ty(&inner), codes.join(", ")), Type::Array(Box::new(inner)))
            }
            ExprKind::Index(base, idx) => {
                let (b, bt) = self.place(base);
                let (i, _) = self.expr(idx, None);
                match bt {
                    Type::Array(t) => (format!("mz::idx(&{}, {}, {})", b, i, l), *t),
                    _ => (format!("mz::idx_txt(&{}, {}, {})", b, i, l), Type::Str),
                }
            }
            ExprKind::Unary(op, inner) => {
                let (c, t) = self.expr(inner, None);
                let code = match (op, &t) {
                    (UnOp::Neg, Type::Int) if !self.checks => format!("{}.wrapping_neg()", c),
                    (UnOp::Neg, Type::Int) => format!("mz::neg({}, {})", c, l),
                    (UnOp::Neg, _) => format!("(-{})", c),
                    (UnOp::Not, _) => format!("(!{})", c),
                };
                (code, t)
            }
            ExprKind::Binary(op, a, b) => self.binary(*op, a, b, l),
            ExprKind::Call(name, args) => {
                if let Some(bi) = Builtin::from_name(name) {
                    return self.builtin(bi, args, l);
                }
                let (params, ret, native) = {
                    let s = &self.sigs[name];
                    (s.params.clone(), s.ret.clone(), s.native)
                };
                if native {
                    let mut codes = Vec::new();
                    for (a, p) in args.iter().zip(&params) {
                        codes.push(match p {
                            Type::Str => format!("&{}", self.place(a).0),
                            Type::Array(_) => format!("&{}.borrow()[..]", self.place(a).0),
                            _ => self.expr(a, Some(p)).0,
                        });
                    }
                    let call = format!("nativo::{}({})", name, codes.join(", "));
                    let code = match &ret {
                        Type::Str => format!("mz::Txt::from({})", call),
                        Type::Array(_) => format!("mz::arr({})", call),
                        _ => call,
                    };
                    return (code, ret);
                }
                let codes: Vec<String> = args.iter().zip(&params).map(|(a, p)| self.expr(a, Some(p)).0).collect();
                (format!("f_{}({})", name, codes.join(", ")), ret)
            }
        }
    }

    fn binary(&mut self, op: BinOp, a: &Expr, b: &Expr, l: usize) -> (String, Type) {
        if matches!(op, BinOp::And | BinOp::Or) {
            let (x, _) = self.expr(a, None);
            let (y, _) = self.expr(b, None);
            return (format!("({} {} {})", x, op.symbol(), y), Type::Bool);
        }
        // comparações e concatenação trabalham por referência
        if matches!(op, BinOp::Eq | BinOp::Ne) {
            let (x, t) = self.place(a);
            let (y, _) = self.place_hint(b, &t);
            return (format!("({} {} {})", x, op.symbol(), y), Type::Bool);
        }
        let (x, t) = self.expr(a, None);
        if t == Type::Str {
            let (x, _) = self.place(a);
            let (y, _) = self.place(b);
            return (format!("mz::concat(&{}, &{})", x, y), Type::Str);
        }
        let (y, _) = self.expr(b, Some(&t));
        let res = match op {
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => Type::Bool,
            _ => t.clone(),
        };
        let code = match (op, &t) {
            (BinOp::Add, Type::Int) if !self.checks => format!("({}).wrapping_add({})", x, y),
            (BinOp::Sub, Type::Int) if !self.checks => format!("({}).wrapping_sub({})", x, y),
            (BinOp::Mul, Type::Int) if !self.checks => format!("({}).wrapping_mul({})", x, y),
            (BinOp::Add, Type::Int) => format!("mz::add({}, {}, {})", x, y, l),
            (BinOp::Sub, Type::Int) => format!("mz::sub({}, {}, {})", x, y, l),
            (BinOp::Mul, Type::Int) => format!("mz::mul({}, {}, {})", x, y, l),
            (BinOp::Div, Type::Int) => format!("mz::div({}, {}, {})", x, y, l),
            (BinOp::Mod, Type::Int) => format!("mz::rem({}, {}, {})", x, y, l),
            _ => format!("({} {} {})", x, op.symbol(), y),
        };
        (code, res)
    }

    fn place_hint(&mut self, e: &Expr, t: &Type) -> (String, Type) {
        if matches!(e.kind, ExprKind::Array(_)) {
            let (c, t) = self.expr(e, Some(t));
            return (format!("({})", c), t);
        }
        self.place(e)
    }

    fn builtin(&mut self, b: Builtin, args: &[Expr], l: usize) -> (String, Type) {
        match b {
            Builtin::Print => {
                let parts: Vec<String> =
                    args.iter().map(|a| format!("&{} as &dyn mz::Mostra", self.place(a).0)).collect();
                (format!("mz::print(&[{}])", parts.join(", ")), Type::Void)
            }
            Builtin::Str => (format!("mz::texto(&{})", self.place(&args[0]).0), Type::Str),
            Builtin::Len => {
                let (c, t) = self.place(&args[0]);
                let f = if t == Type::Str { "len_txt" } else { "len_arr" };
                (format!("mz::{}(&{})", f, c), Type::Int)
            }
            Builtin::Push => {
                let (a, t) = self.place(&args[0]);
                let inner = match t {
                    Type::Array(t) => *t,
                    _ => unreachable!(),
                };
                let (v, _) = self.expr(&args[1], Some(&inner));
                (format!("mz::push(&{}, {})", a, v), Type::Void)
            }
            Builtin::Pop => {
                let (a, t) = self.place(&args[0]);
                let inner = match t {
                    Type::Array(t) => *t,
                    _ => unreachable!(),
                };
                (format!("mz::pop(&{}, {})", a, l), inner)
            }
            Builtin::Int | Builtin::Float => {
                let (c, t) = self.place(&args[0]);
                let code = match (b, t) {
                    (Builtin::Int, Type::Int) | (Builtin::Float, Type::Float) => c,
                    (Builtin::Int, Type::Float) => format!("({} as i64)", c),
                    (Builtin::Float, Type::Int) => format!("({} as f64)", c),
                    (Builtin::Int, _) => format!("mz::txt_int(&{}, {})", c, l),
                    _ => format!("mz::txt_float(&{}, {})", c, l),
                };
                (code, if b == Builtin::Int { Type::Int } else { Type::Float })
            }
            Builtin::Input => match args.first() {
                Some(a) => (format!("mz::input(Some(&{}))", self.place(a).0), Type::Str),
                None => ("mz::input(None)".into(), Type::Str),
            },
            Builtin::Sqrt => {
                let (c, t) = self.place(&args[0]);
                let code = if t == Type::Int { format!("({} as f64).sqrt()", c) } else { format!("{}.sqrt()", c) };
                (code, Type::Float)
            }
            Builtin::Rand => {
                let (c, _) = self.expr(&args[0], None);
                (format!("mz::rand({}, {})", c, l), Type::Int)
            }
            Builtin::Clock => ("mz::clock()".into(), Type::Int),
        }
    }
}

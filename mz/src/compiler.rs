//! Compilador: verifica tipos (tipagem estática e forte) e gera bytecode.
use crate::ast::*;
use crate::Error;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug, Clone, Copy)]
pub enum Op {
    PushInt(i64),
    PushFloat(f64),
    PushBool(bool),
    PushStr(u32),
    PushVoid,
    Load(u32),
    Store(u32),
    AddI,
    SubI,
    MulI,
    DivI,
    ModI,
    NegI,
    AddF,
    SubF,
    MulF,
    DivF,
    ModF,
    NegF,
    Concat,
    LtI,
    LeI,
    GtI,
    GeI,
    LtF,
    LeF,
    GtF,
    GeF,
    Eq,
    Ne,
    Not,
    Jump(u32),
    JumpIfFalse(u32),
    Call(u32),
    Ret,
    Builtin(Builtin, u8),
    MakeArray(u32),
    Index,
    SetIndex,
    Pop,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Builtin {
    Print,
    Str,
    Len,
    Push,
    Pop,
    Int,
    Float,
    Input,
    Sqrt,
    Rand,
    Clock,
}

impl Builtin {
    pub fn from_name(n: &str) -> Option<Builtin> {
        Some(match n {
            "print" | "escreve" => Builtin::Print,
            "str" | "texto" => Builtin::Str,
            "len" | "tamanho" => Builtin::Len,
            "push" | "adiciona" => Builtin::Push,
            "pop" | "remove" => Builtin::Pop,
            "int" | "inteiro" => Builtin::Int,
            "float" | "real" => Builtin::Float,
            "input" | "leia" => Builtin::Input,
            "sqrt" | "raiz" => Builtin::Sqrt,
            "rand" | "aleatorio" => Builtin::Rand,
            "clock" | "relogio" => Builtin::Clock,
            _ => return None,
        })
    }
}

pub struct Function {
    pub name: String,
    pub arity: u32,
    pub locals: u32,
    pub code: Vec<Op>,
    pub lines: Vec<u32>,
}

pub struct Program {
    pub functions: Vec<Function>,
    pub strings: Vec<Rc<str>>,
    pub main: u32,
}

struct Sig {
    idx: u32,
    params: Vec<Type>,
    ret: Type,
    native: bool,
}

struct Local {
    name: String,
    slot: u32,
    ty: Type,
    mutable: bool,
}

#[derive(Default)]
struct LoopCtx {
    breaks: Vec<usize>,
    continues: Vec<usize>,
}

struct Compiler {
    sigs: HashMap<String, Sig>,
    strings: Vec<Rc<str>>,
    string_ids: HashMap<String, u32>,
    code: Vec<Op>,
    lines: Vec<u32>,
    scopes: Vec<Vec<Local>>,
    next_slot: u32,
    max_slot: u32,
    ret: Type,
    loops: Vec<LoopCtx>,
    line: usize,
    allow_native: bool,
}

type R<T> = Result<T, Error>;

fn err<T>(line: usize, msg: impl Into<String>) -> R<T> {
    Err(Error { line, msg: msg.into() })
}

/// Todos os caminhos do bloco terminam com `return`?
fn returns(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|s| match s {
        Stmt::Return { .. } => true,
        Stmt::If { then, els: Some(e), .. } => returns(then) && returns(e),
        _ => false,
    })
}

/// `allow_native`: aceita chamadas a `extern fn` (só no modo nativo,
/// em que o programa é traduzido para Rust).
pub fn compile(funcs: &[Func], allow_native: bool) -> R<Program> {
    let mut c = Compiler {
        sigs: HashMap::new(),
        strings: Vec::new(),
        string_ids: HashMap::new(),
        code: Vec::new(),
        lines: Vec::new(),
        scopes: Vec::new(),
        next_slot: 0,
        max_slot: 0,
        ret: Type::Void,
        loops: Vec::new(),
        line: 1,
        allow_native,
    };
    for (i, f) in funcs.iter().enumerate() {
        if Builtin::from_name(&f.name).is_some() {
            return err(f.line, format!("'{}' é uma função embutida e não pode ser redefinida", f.name));
        }
        if c.sigs.contains_key(&f.name) {
            return err(f.line, format!("função '{}' definida duas vezes", f.name));
        }
        let params = f.params.iter().map(|p| p.1.clone()).collect();
        c.sigs.insert(f.name.clone(), Sig { idx: i as u32, params, ret: f.ret.clone(), native: f.native });
    }
    let main_idx = match c.sigs.get("main") {
        Some(s) if s.native => return err(funcs[s.idx as usize].line, "'main' não pode ser extern"),
        Some(s) if s.params.is_empty() && s.ret == Type::Void => s.idx,
        Some(s) => return err(funcs[s.idx as usize].line, "'main' não pode ter parâmetros nem tipo de retorno"),
        None => return err(1, "programa sem função 'main' (adicione: fn main() { ... })"),
    };
    let mut functions = Vec::with_capacity(funcs.len());
    for f in funcs {
        functions.push(c.function(f)?);
    }
    Ok(Program { functions, strings: c.strings, main: main_idx })
}

impl Compiler {
    fn emit(&mut self, op: Op) -> usize {
        self.code.push(op);
        self.lines.push(self.line as u32);
        self.code.len() - 1
    }

    fn here(&self) -> usize {
        self.code.len()
    }

    fn patch(&mut self, at: usize, target: usize) {
        match &mut self.code[at] {
            Op::Jump(t) | Op::JumpIfFalse(t) => *t = target as u32,
            _ => unreachable!(),
        }
    }

    fn intern(&mut self, s: &str) -> u32 {
        if let Some(&id) = self.string_ids.get(s) {
            return id;
        }
        let id = self.strings.len() as u32;
        self.strings.push(Rc::from(s));
        self.string_ids.insert(s.to_string(), id);
        id
    }

    fn declare(&mut self, name: &str, ty: Type, mutable: bool) -> u32 {
        let slot = self.next_slot;
        self.next_slot += 1;
        self.max_slot = self.max_slot.max(self.next_slot);
        self.scopes.last_mut().unwrap().push(Local { name: name.to_string(), slot, ty, mutable });
        slot
    }

    fn lookup(&self, name: &str) -> Option<(u32, Type, bool)> {
        for scope in self.scopes.iter().rev() {
            for l in scope.iter().rev() {
                if l.name == name {
                    return Some((l.slot, l.ty.clone(), l.mutable));
                }
            }
        }
        None
    }

    fn function(&mut self, f: &Func) -> R<Function> {
        self.code.clear();
        self.lines.clear();
        self.scopes = vec![Vec::new()];
        self.next_slot = 0;
        self.max_slot = 0;
        self.ret = f.ret.clone();
        self.loops.clear();
        self.line = f.line;
        if f.native {
            for (name, ty) in &f.params {
                if *ty == Type::Void {
                    return err(f.line, format!("parâmetro '{}' não pode ser void", name));
                }
            }
            // sem bytecode: o corpo está em Rust
            return Ok(Function { name: f.name.clone(), arity: f.params.len() as u32, locals: f.params.len() as u32, code: vec![Op::PushVoid, Op::Ret], lines: vec![f.line as u32; 2] });
        }
        for (name, ty) in &f.params {
            if *ty == Type::Void {
                return err(f.line, format!("parâmetro '{}' não pode ser void", name));
            }
            if self.scopes[0].iter().any(|l| &l.name == name) {
                return err(f.line, format!("parâmetro '{}' repetido", name));
            }
            self.declare(name, ty.clone(), false);
        }
        self.block(&f.body)?;
        if f.ret != Type::Void && !returns(&f.body) {
            return err(f.line, format!("a função '{}' tem de retornar {} em todos os caminhos", f.name, f.ret));
        }
        self.emit(Op::PushVoid);
        self.emit(Op::Ret);
        Ok(Function {
            name: f.name.clone(),
            arity: f.params.len() as u32,
            locals: self.max_slot,
            code: std::mem::take(&mut self.code),
            lines: std::mem::take(&mut self.lines),
        })
    }

    fn block(&mut self, stmts: &[Stmt]) -> R<()> {
        self.scopes.push(Vec::new());
        let saved = self.next_slot;
        for s in stmts {
            self.stmt(s)?;
        }
        self.scopes.pop();
        self.next_slot = saved;
        Ok(())
    }

    fn cond(&mut self, e: &Expr) -> R<()> {
        let t = self.expr(e, None)?;
        if t != Type::Bool {
            return err(e.line, format!("condição tem de ser bool, encontrado {}", t));
        }
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt) -> R<()> {
        match s {
            Stmt::Let { name, mutable, ty, init, line } => {
                let t = self.expr(init, ty.as_ref())?;
                if t == Type::Void {
                    return err(*line, "não é possível guardar o resultado de uma função void");
                }
                if let Some(decl) = ty {
                    if *decl != t {
                        return err(*line, format!("'{}' foi declarada como {} mas recebe {}", name, decl, t));
                    }
                }
                self.line = *line;
                let slot = self.declare(name, t, *mutable);
                self.emit(Op::Store(slot));
            }
            Stmt::Assign { target, value, line } => match &target.kind {
                ExprKind::Var(name) => {
                    let (slot, ty, mutable) = match self.lookup(name) {
                        Some(v) => v,
                        None => return err(*line, format!("variável '{}' não declarada", name)),
                    };
                    if !mutable {
                        return err(*line, format!("'{}' não é mutável (declare com 'let mut {}')", name, name));
                    }
                    let t = self.expr(value, Some(&ty))?;
                    if t != ty {
                        return err(*line, format!("'{}' é {} mas recebe {}", name, ty, t));
                    }
                    self.line = *line;
                    self.emit(Op::Store(slot));
                }
                ExprKind::Index(base, idx) => {
                    let bt = self.expr(base, None)?;
                    let inner = match bt {
                        Type::Array(t) => *t,
                        Type::Str => return err(*line, "textos (str) são imutáveis"),
                        other => return err(*line, format!("não é possível indexar {}", other)),
                    };
                    if self.expr(idx, None)? != Type::Int {
                        return err(*line, "índice tem de ser int");
                    }
                    let t = self.expr(value, Some(&inner))?;
                    if t != inner {
                        return err(*line, format!("elemento é {} mas recebe {}", inner, t));
                    }
                    self.line = *line;
                    self.emit(Op::SetIndex);
                }
                _ => return err(*line, "lado esquerdo da atribuição inválido"),
            },
            Stmt::Expr(e) => {
                self.expr(e, None)?;
                self.emit(Op::Pop);
            }
            Stmt::If { cond, then, els } => {
                self.cond(cond)?;
                let jf = self.emit(Op::JumpIfFalse(0));
                self.block(then)?;
                match els {
                    Some(els) => {
                        let jend = self.emit(Op::Jump(0));
                        let h = self.here();
                        self.patch(jf, h);
                        self.block(els)?;
                        let h = self.here();
                        self.patch(jend, h);
                    }
                    None => {
                        let h = self.here();
                        self.patch(jf, h);
                    }
                }
            }
            Stmt::While { cond, body } => {
                let start = self.here();
                self.cond(cond)?;
                let jf = self.emit(Op::JumpIfFalse(0));
                self.loops.push(LoopCtx::default());
                self.block(body)?;
                self.emit(Op::Jump(start as u32));
                let end = self.here();
                self.patch(jf, end);
                let ctx = self.loops.pop().unwrap();
                for c in ctx.continues {
                    self.patch(c, start);
                }
                for b in ctx.breaks {
                    self.patch(b, end);
                }
            }
            Stmt::For { var, start, end, body, line } => {
                self.scopes.push(Vec::new());
                let saved = self.next_slot;
                if self.expr(start, None)? != Type::Int {
                    return err(*line, "o início do intervalo tem de ser int");
                }
                self.line = *line;
                let i = self.declare(var, Type::Int, false);
                self.emit(Op::Store(i));
                if self.expr(end, None)? != Type::Int {
                    return err(*line, "o fim do intervalo tem de ser int");
                }
                self.line = *line;
                let lim = self.declare(" fim", Type::Int, false);
                self.emit(Op::Store(lim));
                let top = self.here();
                self.emit(Op::Load(i));
                self.emit(Op::Load(lim));
                self.emit(Op::LtI);
                let jf = self.emit(Op::JumpIfFalse(0));
                self.loops.push(LoopCtx::default());
                self.block(body)?;
                self.line = *line;
                let cont = self.here();
                self.emit(Op::Load(i));
                self.emit(Op::PushInt(1));
                self.emit(Op::AddI);
                self.emit(Op::Store(i));
                self.emit(Op::Jump(top as u32));
                let exit = self.here();
                self.patch(jf, exit);
                let ctx = self.loops.pop().unwrap();
                for c in ctx.continues {
                    self.patch(c, cont);
                }
                for b in ctx.breaks {
                    self.patch(b, exit);
                }
                self.scopes.pop();
                self.next_slot = saved;
            }
            Stmt::Return { value, line } => {
                let ret = self.ret.clone();
                match value {
                    Some(e) => {
                        if ret == Type::Void {
                            return err(*line, "esta função é void e não pode retornar um valor");
                        }
                        let t = self.expr(e, Some(&ret))?;
                        if t != ret {
                            return err(*line, format!("retorno esperado {}, encontrado {}", ret, t));
                        }
                    }
                    None => {
                        if ret != Type::Void {
                            return err(*line, format!("falta o valor de retorno ({})", ret));
                        }
                        self.emit(Op::PushVoid);
                    }
                }
                self.line = *line;
                self.emit(Op::Ret);
            }
            Stmt::Break(line) | Stmt::Continue(line) => {
                if self.loops.is_empty() {
                    return err(*line, "'break'/'continue' fora de um ciclo");
                }
                self.line = *line;
                let j = self.emit(Op::Jump(0));
                let ctx = self.loops.last_mut().unwrap();
                if matches!(s, Stmt::Break(_)) {
                    ctx.breaks.push(j);
                } else {
                    ctx.continues.push(j);
                }
            }
        }
        Ok(())
    }

    fn expr(&mut self, e: &Expr, expect: Option<&Type>) -> R<Type> {
        self.line = e.line;
        match &e.kind {
            ExprKind::Int(v) => {
                self.emit(Op::PushInt(*v));
                Ok(Type::Int)
            }
            ExprKind::Float(v) => {
                self.emit(Op::PushFloat(*v));
                Ok(Type::Float)
            }
            ExprKind::Bool(v) => {
                self.emit(Op::PushBool(*v));
                Ok(Type::Bool)
            }
            ExprKind::Str(s) => {
                let id = self.intern(s);
                self.emit(Op::PushStr(id));
                Ok(Type::Str)
            }
            ExprKind::Var(name) => match self.lookup(name) {
                Some((slot, ty, _)) => {
                    self.emit(Op::Load(slot));
                    Ok(ty)
                }
                None => err(e.line, format!("variável '{}' não declarada", name)),
            },
            ExprKind::Array(items) => {
                let hint = match expect {
                    Some(Type::Array(t)) => Some((**t).clone()),
                    _ => None,
                };
                if items.is_empty() {
                    return match hint {
                        Some(t) => {
                            self.emit(Op::MakeArray(0));
                            Ok(Type::Array(Box::new(t)))
                        }
                        None => err(e.line, "não sei o tipo de []: anote o tipo, ex.: let a: [int] = [];"),
                    };
                }
                let first = self.expr(&items[0], hint.as_ref())?;
                if first == Type::Void {
                    return err(e.line, "array não pode conter void");
                }
                for it in &items[1..] {
                    let t = self.expr(it, Some(&first))?;
                    if t != first {
                        return err(it.line, format!("elementos do array com tipos diferentes: {} e {}", first, t));
                    }
                }
                self.line = e.line;
                self.emit(Op::MakeArray(items.len() as u32));
                Ok(Type::Array(Box::new(first)))
            }
            ExprKind::Index(base, idx) => {
                let bt = self.expr(base, None)?;
                if self.expr(idx, None)? != Type::Int {
                    return err(e.line, "índice tem de ser int");
                }
                self.line = e.line;
                let t = match bt {
                    Type::Array(t) => *t,
                    Type::Str => Type::Str,
                    other => return err(e.line, format!("não é possível indexar {}", other)),
                };
                self.emit(Op::Index);
                Ok(t)
            }
            ExprKind::Unary(op, inner) => {
                let t = self.expr(inner, None)?;
                self.line = e.line;
                match (op, &t) {
                    (UnOp::Neg, Type::Int) => self.emit(Op::NegI),
                    (UnOp::Neg, Type::Float) => self.emit(Op::NegF),
                    (UnOp::Not, Type::Bool) => self.emit(Op::Not),
                    (UnOp::Neg, _) => return err(e.line, format!("'-' não se aplica a {}", t)),
                    (UnOp::Not, _) => return err(e.line, format!("'!' não se aplica a {}", t)),
                };
                Ok(t)
            }
            ExprKind::Binary(op @ (BinOp::And | BinOp::Or), l, r) => {
                self.cond(l)?;
                let jf = self.emit(Op::JumpIfFalse(0));
                if *op == BinOp::And {
                    self.cond(r)?;
                    let jend = self.emit(Op::Jump(0));
                    let h = self.here();
                    self.patch(jf, h);
                    self.emit(Op::PushBool(false));
                    let h = self.here();
                    self.patch(jend, h);
                } else {
                    self.emit(Op::PushBool(true));
                    let jend = self.emit(Op::Jump(0));
                    let h = self.here();
                    self.patch(jf, h);
                    self.cond(r)?;
                    let h = self.here();
                    self.patch(jend, h);
                }
                Ok(Type::Bool)
            }
            ExprKind::Binary(op, l, r) => {
                let lt = self.expr(l, None)?;
                let rt = self.expr(r, Some(&lt))?;
                self.line = e.line;
                if lt != rt {
                    return err(
                        e.line,
                        format!("'{}' com tipos incompatíveis: {} e {} (converta com int()/float()/str())", op.symbol(), lt, rt),
                    );
                }
                use BinOp as B;
                let (o, res) = match (op, &lt) {
                    (B::Add, Type::Int) => (Op::AddI, Type::Int),
                    (B::Sub, Type::Int) => (Op::SubI, Type::Int),
                    (B::Mul, Type::Int) => (Op::MulI, Type::Int),
                    (B::Div, Type::Int) => (Op::DivI, Type::Int),
                    (B::Mod, Type::Int) => (Op::ModI, Type::Int),
                    (B::Add, Type::Float) => (Op::AddF, Type::Float),
                    (B::Sub, Type::Float) => (Op::SubF, Type::Float),
                    (B::Mul, Type::Float) => (Op::MulF, Type::Float),
                    (B::Div, Type::Float) => (Op::DivF, Type::Float),
                    (B::Mod, Type::Float) => (Op::ModF, Type::Float),
                    (B::Add, Type::Str) => (Op::Concat, Type::Str),
                    (B::Lt, Type::Int) => (Op::LtI, Type::Bool),
                    (B::Le, Type::Int) => (Op::LeI, Type::Bool),
                    (B::Gt, Type::Int) => (Op::GtI, Type::Bool),
                    (B::Ge, Type::Int) => (Op::GeI, Type::Bool),
                    (B::Lt, Type::Float) => (Op::LtF, Type::Bool),
                    (B::Le, Type::Float) => (Op::LeF, Type::Bool),
                    (B::Gt, Type::Float) => (Op::GtF, Type::Bool),
                    (B::Ge, Type::Float) => (Op::GeF, Type::Bool),
                    (B::Eq, t) if *t != Type::Void => (Op::Eq, Type::Bool),
                    (B::Ne, t) if *t != Type::Void => (Op::Ne, Type::Bool),
                    _ => return err(e.line, format!("operação '{}' não suportada para {}", op.symbol(), lt)),
                };
                self.emit(o);
                Ok(res)
            }
            ExprKind::Call(name, args) => {
                if let Some(b) = Builtin::from_name(name) {
                    return self.builtin(b, name, args, e.line);
                }
                let (idx, params, ret) = match self.sigs.get(name) {
                    Some(s) if s.native && !self.allow_native => {
                        return err(
                            e.line,
                            format!("'{}' é uma função nativa (Rust); execute com 'mz run --nativo' ou dentro de um projeto", name),
                        )
                    }
                    Some(s) => (s.idx, s.params.clone(), s.ret.clone()),
                    None => return err(e.line, format!("função '{}' não existe", name)),
                };
                if params.len() != args.len() {
                    return err(e.line, format!("'{}' espera {} argumento(s), recebeu {}", name, params.len(), args.len()));
                }
                for (a, p) in args.iter().zip(&params) {
                    let t = self.expr(a, Some(p))?;
                    if t != *p {
                        return err(a.line, format!("argumento de '{}': esperado {}, encontrado {}", name, p, t));
                    }
                }
                self.line = e.line;
                self.emit(Op::Call(idx));
                Ok(ret)
            }
        }
    }

    fn builtin(&mut self, b: Builtin, name: &str, args: &[Expr], line: usize) -> R<Type> {
        let arity = |n: usize| -> R<()> {
            if args.len() != n {
                err(line, format!("'{}' espera {} argumento(s), recebeu {}", name, n, args.len()))
            } else {
                Ok(())
            }
        };
        let ty = match b {
            Builtin::Print => {
                for a in args {
                    if self.expr(a, None)? == Type::Void {
                        return err(line, "não é possível imprimir void");
                    }
                }
                Type::Void
            }
            Builtin::Str => {
                arity(1)?;
                if self.expr(&args[0], None)? == Type::Void {
                    return err(line, "str() de void");
                }
                Type::Str
            }
            Builtin::Len => {
                arity(1)?;
                match self.expr(&args[0], None)? {
                    Type::Str | Type::Array(_) => Type::Int,
                    t => return err(line, format!("len() espera str ou array, recebeu {}", t)),
                }
            }
            Builtin::Push => {
                arity(2)?;
                match self.expr(&args[0], None)? {
                    Type::Array(inner) => {
                        let t = self.expr(&args[1], Some(&inner))?;
                        if t != *inner {
                            return err(line, format!("push(): array de {} não aceita {}", inner, t));
                        }
                        Type::Void
                    }
                    t => return err(line, format!("push() espera um array, recebeu {}", t)),
                }
            }
            Builtin::Pop => {
                arity(1)?;
                match self.expr(&args[0], None)? {
                    Type::Array(inner) => *inner,
                    t => return err(line, format!("pop() espera um array, recebeu {}", t)),
                }
            }
            Builtin::Int | Builtin::Float => {
                arity(1)?;
                match self.expr(&args[0], None)? {
                    Type::Int | Type::Float | Type::Str => {}
                    t => return err(line, format!("{}() não converte {}", name, t)),
                }
                if b == Builtin::Int { Type::Int } else { Type::Float }
            }
            Builtin::Input => {
                if args.len() > 1 {
                    return err(line, "input() aceita no máximo 1 argumento (a pergunta)");
                }
                if let Some(a) = args.first() {
                    if self.expr(a, None)? != Type::Str {
                        return err(line, "input(): a pergunta tem de ser str");
                    }
                }
                Type::Str
            }
            Builtin::Sqrt => {
                arity(1)?;
                match self.expr(&args[0], None)? {
                    Type::Int | Type::Float => Type::Float,
                    t => return err(line, format!("sqrt() espera número, recebeu {}", t)),
                }
            }
            Builtin::Rand => {
                arity(1)?;
                if self.expr(&args[0], None)? != Type::Int {
                    return err(line, "rand(n) espera int");
                }
                Type::Int
            }
            Builtin::Clock => {
                arity(0)?;
                Type::Int
            }
        };
        self.line = line;
        self.emit(Op::Builtin(b, args.len() as u8));
        Ok(ty)
    }
}

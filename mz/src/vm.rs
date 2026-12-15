//! Máquina virtual de pilha. Cada valor ocupa 16 bytes; textos e arrays
//! são partilhados por contagem de referências (sem garbage collector).
use crate::compiler::{Builtin, Op, Program};
use crate::Error;
use std::cell::RefCell;
use std::fmt;
use std::io::{self, BufRead, Write};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Void,
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(Rc<str>),
    Array(Rc<RefCell<Vec<Value>>>),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Void => f.write_str("()"),
            Value::Int(i) => write!(f, "{}", i),
            Value::Float(x) => {
                if x.fract() == 0.0 && x.is_finite() && x.abs() < 1e15 {
                    write!(f, "{:.1}", x)
                } else {
                    write!(f, "{}", x)
                }
            }
            Value::Bool(b) => write!(f, "{}", b),
            Value::Str(s) => f.write_str(s),
            Value::Array(a) => {
                f.write_str("[")?;
                for (i, v) in a.borrow().iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    match v {
                        Value::Str(s) => write!(f, "{:?}", &**s)?,
                        _ => write!(f, "{}", v)?,
                    }
                }
                f.write_str("]")
            }
        }
    }
}

struct Frame {
    func: usize,
    ip: usize,
    base: usize,
}

const MAX_FRAMES: usize = 100_000;

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub fn run(prog: &Program) -> Result<(), Error> {
    let mut stack: Vec<Value> = Vec::with_capacity(256);
    let mut frames: Vec<Frame> = Vec::with_capacity(64);
    let mut rng: u64 = (now_ms() as u64) ^ 0x9E37_79B9_7F4A_7C15 | 1;

    let mut func = &prog.functions[prog.main as usize];
    let mut ip = 0usize;
    let mut base = 0usize;
    stack.resize(func.locals as usize, Value::Void);
    frames.push(Frame { func: prog.main as usize, ip: 0, base: 0 });

    macro_rules! fail {
        ($($a:tt)*) => {
            return Err(Error { line: func.lines[ip - 1] as usize, msg: format!($($a)*) })
        };
    }
    macro_rules! pop {
        () => {
            stack.pop().unwrap()
        };
    }
    macro_rules! pop_int {
        () => {
            match stack.pop() {
                Some(Value::Int(i)) => i,
                _ => unreachable!(),
            }
        };
    }
    macro_rules! pop_float {
        () => {
            match stack.pop() {
                Some(Value::Float(x)) => x,
                _ => unreachable!(),
            }
        };
    }
    macro_rules! int_checked {
        ($m:ident, $sym:expr) => {{
            let b = pop_int!();
            let a = pop_int!();
            match a.$m(b) {
                Some(r) => stack.push(Value::Int(r)),
                None => {
                    if b == 0 && ($sym == "/" || $sym == "%") {
                        fail!("divisão por zero")
                    } else {
                        fail!("estouro de inteiro em {} {} {}", a, $sym, b)
                    }
                }
            }
        }};
    }
    macro_rules! float_op {
        ($op:tt) => {{
            let b = pop_float!();
            let a = pop_float!();
            stack.push(Value::Float(a $op b));
        }};
    }
    macro_rules! cmp_int {
        ($op:tt) => {{
            let b = pop_int!();
            let a = pop_int!();
            stack.push(Value::Bool(a $op b));
        }};
    }
    macro_rules! cmp_float {
        ($op:tt) => {{
            let b = pop_float!();
            let a = pop_float!();
            stack.push(Value::Bool(a $op b));
        }};
    }

    loop {
        let op = func.code[ip];
        ip += 1;
        match op {
            Op::PushInt(v) => stack.push(Value::Int(v)),
            Op::PushFloat(v) => stack.push(Value::Float(v)),
            Op::PushBool(v) => stack.push(Value::Bool(v)),
            Op::PushStr(id) => stack.push(Value::Str(prog.strings[id as usize].clone())),
            Op::PushVoid => stack.push(Value::Void),
            Op::Load(s) => {
                let v = stack[base + s as usize].clone();
                stack.push(v);
            }
            Op::Store(s) => {
                let v = pop!();
                stack[base + s as usize] = v;
            }
            Op::AddI => int_checked!(checked_add, "+"),
            Op::SubI => int_checked!(checked_sub, "-"),
            Op::MulI => int_checked!(checked_mul, "*"),
            Op::DivI => int_checked!(checked_div, "/"),
            Op::ModI => int_checked!(checked_rem, "%"),
            Op::NegI => {
                let a = pop_int!();
                match a.checked_neg() {
                    Some(r) => stack.push(Value::Int(r)),
                    None => fail!("estouro de inteiro em -{}", a),
                }
            }
            Op::AddF => float_op!(+),
            Op::SubF => float_op!(-),
            Op::MulF => float_op!(*),
            Op::DivF => float_op!(/),
            Op::ModF => float_op!(%),
            Op::NegF => {
                let a = pop_float!();
                stack.push(Value::Float(-a));
            }
            Op::Concat => {
                let b = pop!();
                let a = pop!();
                if let (Value::Str(a), Value::Str(b)) = (a, b) {
                    let mut s = String::with_capacity(a.len() + b.len());
                    s.push_str(&a);
                    s.push_str(&b);
                    stack.push(Value::Str(s.into()));
                }
            }
            Op::LtI => cmp_int!(<),
            Op::LeI => cmp_int!(<=),
            Op::GtI => cmp_int!(>),
            Op::GeI => cmp_int!(>=),
            Op::LtF => cmp_float!(<),
            Op::LeF => cmp_float!(<=),
            Op::GtF => cmp_float!(>),
            Op::GeF => cmp_float!(>=),
            Op::Eq => {
                let b = pop!();
                let a = pop!();
                stack.push(Value::Bool(a == b));
            }
            Op::Ne => {
                let b = pop!();
                let a = pop!();
                stack.push(Value::Bool(a != b));
            }
            Op::Not => {
                if let Value::Bool(b) = pop!() {
                    stack.push(Value::Bool(!b));
                }
            }
            Op::Jump(t) => ip = t as usize,
            Op::JumpIfFalse(t) => {
                if let Value::Bool(false) = pop!() {
                    ip = t as usize;
                }
            }
            Op::Call(idx) => {
                if frames.len() >= MAX_FRAMES {
                    fail!("estouro de pilha: recursão profunda demais");
                }
                frames.last_mut().unwrap().ip = ip;
                let callee = &prog.functions[idx as usize];
                let nb = stack.len() - callee.arity as usize;
                stack.resize(nb + callee.locals.max(callee.arity) as usize, Value::Void);
                frames.push(Frame { func: idx as usize, ip: 0, base: nb });
                func = callee;
                ip = 0;
                base = nb;
            }
            Op::Ret => {
                let v = pop!();
                let fr = frames.pop().unwrap();
                stack.truncate(fr.base);
                match frames.last() {
                    None => {
                        let _ = io::stdout().flush();
                        return Ok(());
                    }
                    Some(top) => {
                        func = &prog.functions[top.func];
                        ip = top.ip;
                        base = top.base;
                        stack.push(v);
                    }
                }
            }
            Op::MakeArray(n) => {
                let items = stack.split_off(stack.len() - n as usize);
                stack.push(Value::Array(Rc::new(RefCell::new(items))));
            }
            Op::Index => {
                let i = pop_int!();
                match pop!() {
                    Value::Array(a) => {
                        let a = a.borrow();
                        if i < 0 || i as usize >= a.len() {
                            fail!("índice {} fora dos limites (tamanho {})", i, a.len());
                        }
                        stack.push(a[i as usize].clone());
                    }
                    Value::Str(s) => {
                        let c = if i >= 0 { s.chars().nth(i as usize) } else { None };
                        match c {
                            Some(c) => stack.push(Value::Str(c.to_string().into())),
                            None => fail!("índice {} fora dos limites (tamanho {})", i, s.chars().count()),
                        }
                    }
                    _ => unreachable!(),
                }
            }
            Op::SetIndex => {
                let v = pop!();
                let i = pop_int!();
                if let Value::Array(a) = pop!() {
                    let mut a = a.borrow_mut();
                    if i < 0 || i as usize >= a.len() {
                        fail!("índice {} fora dos limites (tamanho {})", i, a.len());
                    }
                    a[i as usize] = v;
                }
            }
            Op::Pop => {
                stack.pop();
            }
            Op::Builtin(b, n) => {
                let args = stack.split_off(stack.len() - n as usize);
                let result = match b {
                    Builtin::Print => {
                        let out = io::stdout();
                        let mut out = out.lock();
                        for (i, a) in args.iter().enumerate() {
                            if i > 0 {
                                let _ = out.write_all(b" ");
                            }
                            let _ = write!(out, "{}", a);
                        }
                        let _ = out.write_all(b"\n");
                        Value::Void
                    }
                    Builtin::Str => Value::Str(args[0].to_string().into()),
                    Builtin::Len => match &args[0] {
                        Value::Str(s) => Value::Int(s.chars().count() as i64),
                        Value::Array(a) => Value::Int(a.borrow().len() as i64),
                        _ => unreachable!(),
                    },
                    Builtin::Push => {
                        let mut it = args.into_iter();
                        if let (Some(Value::Array(a)), Some(v)) = (it.next(), it.next()) {
                            a.borrow_mut().push(v);
                        }
                        Value::Void
                    }
                    Builtin::Pop => match &args[0] {
                        Value::Array(a) => match a.borrow_mut().pop() {
                            Some(v) => v,
                            None => fail!("pop() em array vazio"),
                        },
                        _ => unreachable!(),
                    },
                    Builtin::Int => match &args[0] {
                        Value::Int(i) => Value::Int(*i),
                        Value::Float(x) => Value::Int(*x as i64),
                        Value::Str(s) => match s.trim().parse::<i64>() {
                            Ok(i) => Value::Int(i),
                            Err(_) => fail!("não é possível converter \"{}\" para int", s),
                        },
                        _ => unreachable!(),
                    },
                    Builtin::Float => match &args[0] {
                        Value::Int(i) => Value::Float(*i as f64),
                        Value::Float(x) => Value::Float(*x),
                        Value::Str(s) => match s.trim().parse::<f64>() {
                            Ok(x) => Value::Float(x),
                            Err(_) => fail!("não é possível converter \"{}\" para float", s),
                        },
                        _ => unreachable!(),
                    },
                    Builtin::Input => {
                        let mut out = io::stdout();
                        if let Some(Value::Str(p)) = args.first() {
                            let _ = out.write_all(p.as_bytes());
                        }
                        let _ = out.flush();
                        let mut line = String::new();
                        let _ = io::stdin().lock().read_line(&mut line);
                        Value::Str(line.trim_end_matches(['\n', '\r']).into())
                    }
                    Builtin::Sqrt => match &args[0] {
                        Value::Int(i) => Value::Float((*i as f64).sqrt()),
                        Value::Float(x) => Value::Float(x.sqrt()),
                        _ => unreachable!(),
                    },
                    Builtin::Rand => {
                        let n = match &args[0] {
                            Value::Int(n) => *n,
                            _ => unreachable!(),
                        };
                        if n <= 0 {
                            fail!("rand(n) precisa de n > 0, recebeu {}", n);
                        }
                        rng ^= rng << 13;
                        rng ^= rng >> 7;
                        rng ^= rng << 17;
                        Value::Int((rng % n as u64) as i64)
                    }
                    Builtin::Clock => Value::Int(now_ms()),
                };
                stack.push(result);
            }
        }
    }
}

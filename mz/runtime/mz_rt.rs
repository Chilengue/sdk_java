//! Runtime da linguagem MZ para o modo nativo (código Rust gerado pelo `mz`).
//! Gerado automaticamente — não edite; é reescrito a cada compilação.
#![allow(dead_code)]
use std::cell::{Cell, RefCell};
use std::fmt::Write as _;
use std::io::{self, BufRead, Write};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

/// `str` da MZ: texto imutável partilhado.
pub type Txt = Rc<str>;
/// `[T]` da MZ: array partilhado por referência.
pub type Arr<T> = Rc<RefCell<Vec<T>>>;

#[inline]
pub fn txt(s: &str) -> Txt {
    Rc::from(s)
}

#[inline]
pub fn arr<T>(v: Vec<T>) -> Arr<T> {
    Rc::new(RefCell::new(v))
}

#[cold]
#[inline(never)]
pub fn falha(msg: String, linha: u32) -> ! {
    let _ = io::stdout().flush();
    eprintln!("erro de execução: {}\n  --> linha {}", msg, linha);
    std::process::exit(1)
}

// ---------- inteiros com verificação de estouro ----------
#[inline(always)]
pub fn add(a: i64, b: i64, l: u32) -> i64 {
    match a.checked_add(b) {
        Some(r) => r,
        None => falha(format!("estouro de inteiro em {} + {}", a, b), l),
    }
}
#[inline(always)]
pub fn sub(a: i64, b: i64, l: u32) -> i64 {
    match a.checked_sub(b) {
        Some(r) => r,
        None => falha(format!("estouro de inteiro em {} - {}", a, b), l),
    }
}
#[inline(always)]
pub fn mul(a: i64, b: i64, l: u32) -> i64 {
    match a.checked_mul(b) {
        Some(r) => r,
        None => falha(format!("estouro de inteiro em {} * {}", a, b), l),
    }
}
#[inline(always)]
pub fn div(a: i64, b: i64, l: u32) -> i64 {
    if b == 0 {
        falha("divisão por zero".into(), l)
    }
    match a.checked_div(b) {
        Some(r) => r,
        None => falha(format!("estouro de inteiro em {} / {}", a, b), l),
    }
}
#[inline(always)]
pub fn rem(a: i64, b: i64, l: u32) -> i64 {
    if b == 0 {
        falha("divisão por zero".into(), l)
    }
    match a.checked_rem(b) {
        Some(r) => r,
        None => falha(format!("estouro de inteiro em {} % {}", a, b), l),
    }
}
#[inline(always)]
pub fn neg(a: i64, l: u32) -> i64 {
    match a.checked_neg() {
        Some(r) => r,
        None => falha(format!("estouro de inteiro em -{}", a), l),
    }
}

// ---------- texto ----------
pub fn concat(a: &str, b: &str) -> Txt {
    let mut s = String::with_capacity(a.len() + b.len());
    s.push_str(a);
    s.push_str(b);
    Rc::from(s)
}

pub fn len_txt(s: &str) -> i64 {
    s.chars().count() as i64
}

pub fn idx_txt(s: &str, i: i64, l: u32) -> Txt {
    let c = if i >= 0 { s.chars().nth(i as usize) } else { None };
    match c {
        Some(c) => Rc::from(c.to_string()),
        None => falha(format!("índice {} fora dos limites (tamanho {})", i, s.chars().count()), l),
    }
}

pub fn txt_int(s: &str, l: u32) -> i64 {
    match s.trim().parse() {
        Ok(v) => v,
        Err(_) => falha(format!("não é possível converter \"{}\" para int", s), l),
    }
}

pub fn txt_float(s: &str, l: u32) -> f64 {
    match s.trim().parse() {
        Ok(v) => v,
        Err(_) => falha(format!("não é possível converter \"{}\" para float", s), l),
    }
}

// ---------- arrays ----------
#[inline(always)]
pub fn idx<T: Clone>(a: &Arr<T>, i: i64, l: u32) -> T {
    let a = a.borrow();
    match a.get(i as usize) {
        Some(v) if i >= 0 => v.clone(),
        _ => falha(format!("índice {} fora dos limites (tamanho {})", i, a.len()), l),
    }
}

#[inline(always)]
pub fn set<T>(a: &Arr<T>, i: i64, v: T, l: u32) {
    let mut a = a.borrow_mut();
    let n = a.len();
    match a.get_mut(i as usize) {
        Some(x) if i >= 0 => *x = v,
        _ => falha(format!("índice {} fora dos limites (tamanho {})", i, n), l),
    }
}

#[inline]
pub fn len_arr<T>(a: &Arr<T>) -> i64 {
    a.borrow().len() as i64
}

#[inline]
pub fn push<T>(a: &Arr<T>, v: T) {
    a.borrow_mut().push(v)
}

pub fn pop<T>(a: &Arr<T>, l: u32) -> T {
    match a.borrow_mut().pop() {
        Some(v) => v,
        None => falha("pop() em array vazio".into(), l),
    }
}

// ---------- mostrar valores (print / str) ----------
pub trait Mostra {
    fn mostra(&self, f: &mut String);
    fn mostra_dentro(&self, f: &mut String) {
        self.mostra(f)
    }
}

impl Mostra for i64 {
    fn mostra(&self, f: &mut String) {
        let _ = write!(f, "{}", self);
    }
}

impl Mostra for f64 {
    fn mostra(&self, f: &mut String) {
        let x = *self;
        if x.fract() == 0.0 && x.is_finite() && x.abs() < 1e15 {
            let _ = write!(f, "{:.1}", x);
        } else {
            let _ = write!(f, "{}", x);
        }
    }
}

impl Mostra for bool {
    fn mostra(&self, f: &mut String) {
        let _ = write!(f, "{}", self);
    }
}

impl Mostra for () {
    fn mostra(&self, f: &mut String) {
        f.push_str("()");
    }
}

impl Mostra for Rc<str> {
    fn mostra(&self, f: &mut String) {
        f.push_str(self);
    }
    fn mostra_dentro(&self, f: &mut String) {
        let _ = write!(f, "{:?}", &**self);
    }
}

impl<T: Mostra> Mostra for Rc<RefCell<Vec<T>>> {
    fn mostra(&self, f: &mut String) {
        f.push('[');
        for (i, v) in self.borrow().iter().enumerate() {
            if i > 0 {
                f.push_str(", ");
            }
            v.mostra_dentro(f);
        }
        f.push(']');
    }
}

pub fn print(args: &[&dyn Mostra]) {
    let mut s = String::new();
    for (i, a) in args.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        a.mostra(&mut s);
    }
    s.push('\n');
    let _ = io::stdout().lock().write_all(s.as_bytes());
}

pub fn texto(x: &dyn Mostra) -> Txt {
    let mut s = String::new();
    x.mostra(&mut s);
    Rc::from(s)
}

// ---------- entrada, aleatório, tempo ----------
pub fn input(pergunta: Option<&str>) -> Txt {
    let mut out = io::stdout();
    if let Some(p) = pergunta {
        let _ = out.write_all(p.as_bytes());
    }
    let _ = out.flush();
    let mut line = String::new();
    let _ = io::stdin().lock().read_line(&mut line);
    Rc::from(line.trim_end_matches(['\n', '\r']))
}

pub fn clock() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

thread_local! {
    static RNG: Cell<u64> = Cell::new((clock() as u64) ^ 0x9E37_79B9_7F4A_7C15 | 1);
}

pub fn rand(n: i64, l: u32) -> i64 {
    if n <= 0 {
        falha(format!("rand(n) precisa de n > 0, recebeu {}", n), l)
    }
    RNG.with(|r| {
        let mut x = r.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        r.set(x);
        (x % n as u64) as i64
    })
}

/// Corre `main` numa thread com pilha grande (recursão profunda).
pub fn iniciar(main: fn()) {
    let h = std::thread::Builder::new().stack_size(256 << 20).spawn(main).expect("não foi possível criar a thread");
    let ok = h.join().is_ok();
    let _ = io::stdout().flush();
    if !ok {
        std::process::exit(101);
    }
}

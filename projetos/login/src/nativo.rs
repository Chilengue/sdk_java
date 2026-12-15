//! Funções nativas (Rust) usadas pelo login em MZ através de `extern fn`.
//!
//! As senhas nunca são guardadas: guarda-se só o hash Argon2id, com um
//! "salt" aleatório diferente para cada conta.
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use std::fs;
use std::io::{self, BufRead, IsTerminal, Write};

/// Uma linha por conta: `nome:hash`
const FICHEIRO: &str = "utilizadores.txt";

fn carregar() -> Vec<(String, String)> {
    fs::read_to_string(FICHEIRO)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once(':'))
        .map(|(n, h)| (n.to_string(), h.to_string()))
        .collect()
}

fn gerar_hash(senha: &str) -> Option<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default().hash_password(senha.as_bytes(), &salt).ok().map(|h| h.to_string())
}

/// Executa `f` com o eco do teclado desligado (o que se escreve não aparece).
#[cfg(windows)]
fn sem_eco<T>(f: impl FnOnce() -> T) -> T {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(n: u32) -> *mut c_void;
        fn GetConsoleMode(h: *mut c_void, modo: *mut u32) -> i32;
        fn SetConsoleMode(h: *mut c_void, modo: u32) -> i32;
    }
    const STD_INPUT_HANDLE: u32 = -10i32 as u32;
    const ENABLE_ECHO_INPUT: u32 = 0x0004;
    unsafe {
        let h = GetStdHandle(STD_INPUT_HANDLE);
        let mut modo = 0;
        let ok = GetConsoleMode(h, &mut modo) != 0;
        if ok {
            SetConsoleMode(h, modo & !ENABLE_ECHO_INPUT);
        }
        let r = f();
        if ok {
            SetConsoleMode(h, modo);
        }
        r
    }
}

#[cfg(not(windows))]
fn sem_eco<T>(f: impl FnOnce() -> T) -> T {
    use std::process::Command;
    let _ = Command::new("stty").arg("-echo").status();
    let r = f();
    let _ = Command::new("stty").arg("echo").status();
    r
}

fn ler_linha() -> String {
    let mut s = String::new();
    let _ = io::stdin().lock().read_line(&mut s);
    s.trim_end_matches(['\r', '\n']).to_string()
}

/// Lê a senha sem a mostrar no ecrã (ou normalmente, se a entrada não for um terminal).
pub fn ler_senha(pergunta: &str) -> String {
    print!("{}", pergunta);
    let _ = io::stdout().flush();
    if io::stdin().is_terminal() {
        let s = sem_eco(ler_linha);
        println!();
        return s;
    }
    ler_linha()
}

pub fn utilizador_existe(nome: &str) -> bool {
    carregar().iter().any(|(n, _)| n == nome)
}

pub fn guardar_utilizador(nome: &str, senha: &str) -> bool {
    if nome.is_empty() || nome.contains([':', '\n', '\r']) || utilizador_existe(nome) {
        return false;
    }
    let Some(hash) = gerar_hash(senha) else { return false };
    let ficheiro = fs::OpenOptions::new().create(true).append(true).open(FICHEIRO);
    match ficheiro {
        Ok(mut f) => writeln!(f, "{}:{}", nome, hash).is_ok(),
        Err(_) => false,
    }
}

pub fn verificar_senha(nome: &str, senha: &str) -> bool {
    match carregar().iter().find(|(n, _)| n == nome) {
        Some((_, hash)) => PasswordHash::new(hash)
            .map(|h| Argon2::default().verify_password(senha.as_bytes(), &h).is_ok())
            .unwrap_or(false),
        None => {
            // Gasta o mesmo tempo que uma verificação real, para não
            // revelar (pelo tempo de resposta) se o nome existe.
            let _ = gerar_hash(senha);
            false
        }
    }
}

pub fn alterar_senha(nome: &str, nova: &str) -> bool {
    let Some(hash) = gerar_hash(nova) else { return false };
    let mut contas = carregar();
    let Some(conta) = contas.iter_mut().find(|(n, _)| n == nome) else { return false };
    conta.1 = hash;
    let texto: String = contas.iter().map(|(n, h)| format!("{}:{}\n", n, h)).collect();
    // escreve num ficheiro temporário e troca: nunca fica meio escrito
    let tmp = format!("{}.tmp", FICHEIRO);
    fs::write(&tmp, texto).is_ok() && fs::rename(&tmp, FICHEIRO).is_ok()
}

pub fn total_utilizadores() -> i64 {
    carregar().len() as i64
}

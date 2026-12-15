//! `mz` — ferramenta de linha de comandos do SDK da linguagem MZ.
mod ast;
mod codegen;
mod compiler;
mod lexer;
mod parser;
mod projeto;
mod vm;

use std::env;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::exit;

pub struct Error {
    pub line: usize,
    pub msg: String,
}

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Marca no fim de um executável gerado por `mz build` (modo VM).
const MAGIC: &[u8; 8] = b"MZPKG01\0";

/// Argumentos da linha de comandos já separados.
struct Args {
    cmd: String,
    file: Option<String>,
    nativo: bool,
    rapido: bool,
    saida: Option<String>,
}

fn parse_args() -> Args {
    let mut it = env::args().skip(1);
    let cmd = it.next().unwrap_or_else(|| "help".into());
    let mut a = Args { cmd, file: None, nativo: false, rapido: false, saida: None };
    while let Some(x) = it.next() {
        match x.as_str() {
            "--nativo" | "--native" | "-n" => a.nativo = true,
            "--rapido" | "--rápido" | "--fast" => {
                a.nativo = true;
                a.rapido = true;
            }
            "-o" => a.saida = it.next(),
            _ if a.file.is_none() => a.file = Some(x),
            _ => {}
        }
    }
    a
}

fn main() {
    // Executável gerado por `mz build` (modo VM): corre o programa embutido.
    if let Some(src) = embedded_source() {
        exit(run_vm("<programa>", &src));
    }

    let mut a = parse_args();
    if a.cmd.ends_with(".mz") {
        a.file = Some(std::mem::replace(&mut a.cmd, "run".into()));
    }
    let code = match a.cmd.as_str() {
        "run" | "executa" => cmd_run(&a),
        "build" | "compila" => cmd_build(&a),
        "check" | "verifica" => cmd_check(&a),
        "dis" => with_source(&a, |path, src| match compile_source(src, false) {
            Ok(p) => {
                disassemble(&p);
                0
            }
            Err(e) => report("erro", path, src, &e),
        }),
        "rust" => with_source(&a, |path, src| {
            match lexer::lex(src).and_then(|t| parser::Parser::new(t).program()).and_then(|f| {
                compiler::compile(&f, true)?;
                Ok(f)
            }) {
                Ok(f) => {
                    print!("{}", codegen::generate(&f, true));
                    0
                }
                Err(e) => report("erro", path, src, &e),
            }
        }),
        "new" | "novo" => match &a.file {
            Some(n) => projeto::novo(n),
            None => {
                eprintln!("uso: mz new <nome>");
                2
            }
        },
        "version" | "--version" | "-V" => {
            println!("mz {}", VERSION);
            0
        }
        "help" | "--help" | "-h" | "ajuda" => {
            help();
            0
        }
        other => {
            eprintln!("comando desconhecido: '{}'\n", other);
            help();
            2
        }
    };
    exit(code);
}

fn help() {
    println!(
        "mz {VERSION} — SDK da linguagem MZ

FICHEIROS:
  mz run <arquivo.mz>              executa na máquina virtual (arranque instantâneo)
  mz run <arquivo.mz> --nativo     traduz para Rust, compila e executa (velocidade de Rust)
  mz build <arquivo.mz> [-o app]   gera um executável (VM embutida)
  mz build <arquivo.mz> --nativo   gera um executável nativo otimizado
  ... --rapido                     nativo sem verificar estouro de inteiros (igual a Rust release)
  mz check <arquivo.mz>            só verifica sintaxe e tipos
  mz dis <arquivo.mz>              mostra o bytecode
  mz rust <arquivo.mz>             mostra o código Rust gerado

PROJETOS (pasta com mz.toml):
  mz new <nome>                    cria um projeto
  mz run                           compila (nativo) e executa o projeto
  mz build [-o app]                gera o executável nativo do projeto
  mz check                         verifica o projeto

  mz version                       mostra a versão"
    );
}

pub fn compile_source(src: &str, allow_native: bool) -> Result<compiler::Program, Error> {
    let toks = lexer::lex(src)?;
    let funcs = parser::Parser::new(toks).program()?;
    compiler::compile(&funcs, allow_native)
}

fn run_vm(path: &str, src: &str) -> i32 {
    match compile_source(src, false) {
        Ok(p) => match vm::run(&p) {
            Ok(()) => 0,
            Err(e) => report("erro de execução", path, src, &e),
        },
        Err(e) => report("erro", path, src, &e),
    }
}

pub fn report(kind: &str, path: &str, src: &str, e: &Error) -> i32 {
    eprintln!("{}: {}", kind, e.msg);
    eprintln!("  --> {}:{}", path, e.line);
    if let Some(l) = src.lines().nth(e.line.saturating_sub(1)) {
        eprintln!("{:>4} | {}", e.line, l.trim_start_matches('\u{feff}'));
    }
    1
}

/// Projeto (mz.toml) a partir da pasta atual.
fn projeto_atual(a: &Args) -> Result<projeto::Alvo, i32> {
    let mut p = projeto_dir()?;
    if a.rapido {
        p.verificar = false;
    }
    Ok(p)
}

fn projeto_dir() -> Result<projeto::Alvo, i32> {
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    match projeto::encontrar(&cwd) {
        Some(dir) => projeto::carregar(&dir).map_err(|e| {
            eprintln!("erro: {}", e);
            1
        }),
        None => {
            eprintln!("erro: indique um ficheiro .mz ou entre numa pasta de projeto (com mz.toml)");
            eprintln!("      crie um projeto com: mz new <nome>");
            Err(2)
        }
    }
}

fn alvo_ficheiro(file: &str, a: &Args) -> Result<projeto::Alvo, i32> {
    let mut p = projeto::de_ficheiro(Path::new(file)).map_err(|e| {
        eprintln!("erro: {}", e);
        1
    })?;
    if a.rapido {
        p.verificar = false;
    }
    Ok(p)
}

fn cmd_run(a: &Args) -> i32 {
    match (&a.file, a.nativo) {
        (None, _) => match projeto_atual(a) {
            Ok(p) => projeto::executar(&p),
            Err(c) => c,
        },
        (Some(f), true) => match alvo_ficheiro(f, a) {
            Ok(p) => projeto::executar(&p),
            Err(c) => c,
        },
        (Some(_), false) => with_source(a, run_vm),
    }
}

fn cmd_build(a: &Args) -> i32 {
    let exe = |nome: &Path| nome.with_extension(env::consts::EXE_EXTENSION);
    match (&a.file, a.nativo) {
        (None, _) => match projeto_atual(a) {
            Ok(p) => {
                let saida = a.saida.as_ref().map(PathBuf::from).unwrap_or_else(|| exe(&p.dir.join(&p.nome)));
                projeto::gerar_exe(&p, &saida)
            }
            Err(c) => c,
        },
        (Some(f), true) => match alvo_ficheiro(f, a) {
            Ok(p) => {
                let saida = a.saida.as_ref().map(PathBuf::from).unwrap_or_else(|| exe(Path::new(f)));
                projeto::gerar_exe(&p, &saida)
            }
            Err(c) => c,
        },
        (Some(f), false) => build_vm(f, a.saida.as_deref()),
    }
}

fn cmd_check(a: &Args) -> i32 {
    let path = match &a.file {
        Some(f) => f.clone(),
        None => match projeto_atual(a) {
            Ok(p) => p.principal.to_string_lossy().into_owned(),
            Err(c) => return c,
        },
    };
    match fs::read_to_string(&path) {
        Ok(src) => match compile_source(&src, true) {
            Ok(p) => {
                println!("ok: {} sem erros ({} funções)", path, p.functions.len());
                0
            }
            Err(e) => report("erro", &path, &src, &e),
        },
        Err(e) => {
            eprintln!("erro: não foi possível ler '{}': {}", path, e);
            1
        }
    }
}

fn with_source(a: &Args, f: impl Fn(&str, &str) -> i32) -> i32 {
    let Some(path) = &a.file else {
        eprintln!("uso: mz {} <arquivo.mz>", a.cmd);
        return 2;
    };
    match fs::read_to_string(path) {
        Ok(src) => f(path, &src),
        Err(e) => {
            eprintln!("erro: não foi possível ler '{}': {}", path, e);
            1
        }
    }
}

fn build_vm(file: &str, saida: Option<&str>) -> i32 {
    let src = match fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("erro: não foi possível ler '{}': {}", file, e);
            return 1;
        }
    };
    if let Err(e) = compile_source(&src, false) {
        return report("erro", file, &src, &e);
    }
    let out = match saida {
        Some(o) => PathBuf::from(o),
        None => Path::new(file).with_extension(env::consts::EXE_EXTENSION),
    };
    let result = (|| -> std::io::Result<u64> {
        let mut bytes = fs::read(env::current_exe()?)?;
        bytes.extend_from_slice(src.as_bytes());
        bytes.extend_from_slice(&(src.len() as u64).to_le_bytes());
        bytes.extend_from_slice(MAGIC);
        fs::write(&out, &bytes)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&out, fs::Permissions::from_mode(0o755))?;
        }
        Ok(bytes.len() as u64)
    })();
    match result {
        Ok(size) => {
            println!("compilado: {} -> {} ({} KB)", file, out.display(), size / 1024);
            0
        }
        Err(e) => {
            eprintln!("erro ao gerar '{}': {}", out.display(), e);
            1
        }
    }
}

fn embedded_source() -> Option<String> {
    let mut f = fs::File::open(env::current_exe().ok()?).ok()?;
    let size = f.metadata().ok()?.len();
    if size < 16 {
        return None;
    }
    f.seek(SeekFrom::End(-16)).ok()?;
    let mut tail = [0u8; 16];
    f.read_exact(&mut tail).ok()?;
    if &tail[8..] != MAGIC {
        return None;
    }
    let len = u64::from_le_bytes(tail[..8].try_into().ok()?);
    if len + 16 > size {
        return None;
    }
    f.seek(SeekFrom::End(-16 - len as i64)).ok()?;
    let mut buf = vec![0; len as usize];
    f.read_exact(&mut buf).ok()?;
    String::from_utf8(buf).ok()
}

fn disassemble(p: &compiler::Program) {
    for f in &p.functions {
        println!("fn {}  (argumentos: {}, locais: {})", f.name, f.arity, f.locals);
        for (i, op) in f.code.iter().enumerate() {
            match op {
                compiler::Op::PushStr(id) => println!("  {:4}  PushStr {:?}", i, &*p.strings[*id as usize]),
                _ => println!("  {:4}  {:?}", i, op),
            }
        }
        println!();
    }
}

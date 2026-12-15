//! Projetos MZ (mz.toml) e compilação nativa: MZ -> Rust -> executável.
use crate::{codegen, compiler, lexer, parser, report};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Alvo {
    /// pasta onde fica a pasta de compilação `alvo/`
    pub dir: PathBuf,
    pub nome: String,
    /// ficheiro .mz principal
    pub principal: PathBuf,
    /// linhas da secção [dependencias] (formato Cargo)
    pub deps: Vec<String>,
    pub toolchain: Option<String>,
    /// verificar estouro de inteiros (mz.toml: verificar_estouro)
    pub verificar: bool,
}

/// Procura `mz.toml` na pasta indicada e nas pastas acima.
pub fn encontrar(inicio: &Path) -> Option<PathBuf> {
    let mut d = Some(inicio);
    while let Some(dir) = d {
        if dir.join("mz.toml").is_file() {
            return Some(dir.to_path_buf());
        }
        d = dir.parent();
    }
    None
}

fn unquote(v: &str) -> String {
    v.trim().trim_matches('"').to_string()
}

/// Lê `mz.toml` (formato TOML simples).
pub fn carregar(dir: &Path) -> Result<Alvo, String> {
    let path = dir.join("mz.toml");
    let txt = fs::read_to_string(&path).map_err(|e| format!("não foi possível ler {}: {}", path.display(), e))?;
    let mut alvo = Alvo {
        dir: dir.to_path_buf(),
        nome: dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "programa".into()),
        principal: dir.join("src").join("main.mz"),
        deps: Vec::new(),
        toolchain: None,
        verificar: true,
    };
    let mut secao = String::new();
    for raw in txt.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            secao = line.trim_matches(|c| c == '[' || c == ']').trim().to_string();
            continue;
        }
        match secao.as_str() {
            "projeto" | "package" => {
                if let Some((k, v)) = line.split_once('=') {
                    match k.trim() {
                        "nome" | "name" => alvo.nome = unquote(v),
                        "principal" | "main" => alvo.principal = dir.join(unquote(v)),
                        "toolchain" => alvo.toolchain = Some(unquote(v)),
                        "verificar_estouro" => alvo.verificar = unquote(v) != "false",
                        _ => {}
                    }
                }
            }
            "dependencias" | "dependências" | "dependencies" => alvo.deps.push(line.to_string()),
            _ => {}
        }
    }
    Ok(alvo)
}

/// Alvo para um único ficheiro .mz (usa o mz.toml da pasta, se existir).
pub fn de_ficheiro(file: &Path) -> Result<Alvo, String> {
    let dir = file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")).to_path_buf();
    let mut alvo = match encontrar(&dir) {
        Some(p) => carregar(&p)?,
        None => Alvo {
            dir: dir.clone(),
            nome: String::new(),
            principal: PathBuf::new(),
            deps: Vec::new(),
            toolchain: None,
            verificar: true,
        },
    };
    alvo.dir = dir;
    alvo.nome = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "programa".into());
    alvo.principal = file.to_path_buf();
    Ok(alvo)
}

/// Nome válido para um pacote Cargo.
fn nome_pacote(n: &str) -> String {
    let mut s: String =
        n.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    if s.is_empty() || s.starts_with(|c: char| c.is_ascii_digit()) {
        s.insert_str(0, "mz_");
    }
    s
}

/// Escreve só se o conteúdo mudou (mantém a compilação incremental rápida).
fn escrever(path: &Path, conteudo: &str) -> Result<(), String> {
    if fs::read_to_string(path).map(|c| c == conteudo).unwrap_or(false) {
        return Ok(());
    }
    fs::write(path, conteudo).map_err(|e| format!("não foi possível escrever {}: {}", path.display(), e))
}

/// Traduz para Rust e compila. Devolve o caminho do executável.
pub fn compilar(a: &Alvo) -> Result<PathBuf, i32> {
    let falha = |msg: String| {
        eprintln!("erro: {}", msg);
        1
    };
    let file = a.principal.to_string_lossy().into_owned();
    let src = fs::read_to_string(&a.principal).map_err(|e| falha(format!("não foi possível ler '{}': {}", file, e)))?;

    // 1. verificar (sintaxe + tipos), aceitando extern fn
    let funcs = lexer::lex(&src)
        .and_then(|t| parser::Parser::new(t).program())
        .and_then(|f| compiler::compile(&f, true).map(|_| f))
        .map_err(|e| report("erro", &file, &src, &e))?;

    // 2. código nativo do utilizador
    let nativas: Vec<_> = funcs.iter().filter(|f| f.native).collect();
    let pasta_src = a.principal.parent().unwrap_or(Path::new("."));
    let nativo_rs = pasta_src.join("nativo.rs");
    let codigo_nativo = if nativas.is_empty() {
        None
    } else {
        match fs::read_to_string(&nativo_rs) {
            Ok(c) => {
                let em_falta: Vec<_> = nativas
                    .iter()
                    .filter(|f| !c.contains(&format!("fn {}(", f.name)) && !c.contains(&format!("fn {}<", f.name)))
                    .collect();
                if !em_falta.is_empty() {
                    eprintln!("erro: {} não tem estas funções (declaradas com 'extern fn'):\n", nativo_rs.display());
                    for f in em_falta {
                        eprintln!("{} {{\n    todo!()\n}}\n", codegen::native_signature(f));
                    }
                    return Err(1);
                }
                Some(c)
            }
            Err(_) => {
                eprintln!("erro: o programa usa 'extern fn' mas não existe {}", nativo_rs.display());
                eprintln!("crie esse ficheiro com:\n");
                for f in &nativas {
                    eprintln!("{} {{\n    todo!()\n}}\n", codegen::native_signature(f));
                }
                return Err(1);
            }
        }
    };

    // 3. gerar o projeto Rust em alvo/
    let pkg = nome_pacote(&a.nome);
    let alvo = a.dir.join("alvo");
    let src_dir = alvo.join("src");
    fs::create_dir_all(&src_dir).map_err(|e| falha(format!("não foi possível criar {}: {}", src_dir.display(), e)))?;
    let cargo_toml = format!(
        "# Gerado pelo mz a partir de mz.toml — não edite.\n[package]\nname = \"{pkg}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n\n[dependencies]\n{deps}\n\n[profile.release]\nopt-level = 3\nlto = true\ncodegen-units = 1\npanic = \"abort\"\nstrip = true\n",
        deps = a.deps.join("\n")
    );
    escrever(&alvo.join("Cargo.toml"), &cargo_toml).map_err(falha)?;
    escrever(&alvo.join(".gitignore"), "*\n").map_err(falha)?;
    escrever(&src_dir.join("mz_rt.rs"), codegen::RUNTIME).map_err(falha)?;
    escrever(&src_dir.join("main.rs"), &codegen::generate(&funcs, a.verificar)).map_err(falha)?;
    if let Some(c) = codigo_nativo {
        escrever(&src_dir.join("nativo.rs"), &c).map_err(falha)?;
    }

    // 4. compilar com o cargo
    let mut cmd = Command::new("cargo");
    cmd.args(["build", "--release", "--quiet"]).current_dir(&alvo);
    if let Some(tc) = env::var("MZ_TOOLCHAIN").ok().filter(|s| !s.is_empty()).or_else(|| a.toolchain.clone()) {
        cmd.env("RUSTUP_TOOLCHAIN", tc);
    }
    let status = cmd
        .status()
        .map_err(|e| falha(format!("o modo nativo precisa do Rust (cargo) instalado — https://rustup.rs ({})", e)))?;
    if !status.success() {
        return Err(falha("a compilação nativa falhou (veja as mensagens do Rust acima)".into()));
    }
    Ok(alvo.join("target").join("release").join(format!("{}{}", pkg, env::consts::EXE_SUFFIX)))
}

/// Compila e executa; devolve o código de saída do programa.
pub fn executar(a: &Alvo) -> i32 {
    match compilar(a) {
        Ok(exe) => match Command::new(&exe).status() {
            Ok(s) => s.code().unwrap_or(1),
            Err(e) => {
                eprintln!("erro: não foi possível executar {}: {}", exe.display(), e);
                1
            }
        },
        Err(code) => code,
    }
}

/// Compila e copia o executável para `saida`.
pub fn gerar_exe(a: &Alvo, saida: &Path) -> i32 {
    match compilar(a) {
        Ok(exe) => match fs::copy(&exe, saida) {
            Ok(n) => {
                println!("compilado (nativo): {} -> {} ({} KB)", a.principal.display(), saida.display(), n / 1024);
                0
            }
            Err(e) => {
                eprintln!("erro ao copiar para {}: {}", saida.display(), e);
                1
            }
        },
        Err(code) => code,
    }
}

/// `mz new <nome>`: cria um projeto.
pub fn novo(nome: &str) -> i32 {
    let dir = Path::new(nome);
    if dir.exists() {
        eprintln!("erro: '{}' já existe", nome);
        return 1;
    }
    let base = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| nome.to_string());
    let toml = format!(
        "[projeto]\nnome = \"{base}\"\nprincipal = \"src/main.mz\"\n# false = inteiros sem verificação de estouro (máxima velocidade, como Rust em release)\nverificar_estouro = true\n\n# Bibliotecas Rust (crates.io), no mesmo formato do Cargo.toml:\n[dependencias]\n# rand = \"0.8\"\n"
    );
    let main = format!(
        "// Projeto {base}\n\n// Função escrita em Rust (src/nativo.rs)\nextern fn saudacao(nome: str) -> str;\n\nfn main() {{\n    print(saudacao(\"{base}\"));\n    let mut soma = 0;\n    for i in 0..1000000 {{\n        soma += i % 7;\n    }}\n    print(\"soma:\", soma);\n}}\n"
    );
    let nativo = "// Funções nativas em Rust, chamadas a partir do MZ com `extern fn`.\n// Tipos: int=i64, float=f64, bool=bool, str=&str (parâmetro) / String (retorno),\n//        [T]=&[T] (parâmetro) / Vec<T> (retorno).\n// Pode usar qualquer crate listada em [dependencias] no mz.toml.\n\npub fn saudacao(nome: &str) -> String {\n    format!(\"Olá do Rust, {}!\", nome)\n}\n";
    let r = fs::create_dir_all(dir.join("src"))
        .and_then(|_| fs::write(dir.join("mz.toml"), toml))
        .and_then(|_| fs::write(dir.join("src").join("main.mz"), main))
        .and_then(|_| fs::write(dir.join("src").join("nativo.rs"), nativo))
        .and_then(|_| fs::write(dir.join(".gitignore"), "alvo/\n*.exe\n"));
    if let Err(e) = r {
        eprintln!("erro: {}", e);
        return 1;
    }
    println!("projeto criado: {nome}/\n  mz.toml          configuração e dependências Rust\n  src/main.mz      código MZ\n  src/nativo.rs    funções em Rust (extern fn)\n\n  cd {nome}\n  mz run           compila (nativo) e executa\n  mz build         gera {base}{}", env::consts::EXE_SUFFIX);
    0
}

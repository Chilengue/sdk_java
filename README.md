# SDK da linguagem MZ + jogo Cobra

**MZ** é uma linguagem pequena, feita em Rust, com:

- **Tipagem estática e forte**: os erros de tipo são apanhados antes de o programa correr. `int + float` é erro; converte-se com `float(x)`.
- **Dois modos de execução**:
  - **VM** (`mz run prog.mz`): bytecode numa máquina virtual leve, com arranque instantâneo. Cada valor ocupa 16 bytes e não há garbage collector.
  - **Nativo** (`--nativo`): o MZ é traduzido para Rust e compilado pelo `cargo`, com LTO. Fica **à velocidade do Rust**.
- **Bibliotecas Rust**: `extern fn` chama funções escritas em Rust e pode usar qualquer crate do crates.io.
- **Projetos** com `mz.toml`, **executáveis** independentes e **extensão para o VS Code**.
- **Palavras-chave em inglês ou em português** (`fn`/`funcao`, `if`/`se`, `while`/`enquanto`…).

## Instalar

Precisa do Rust (https://rustup.rs).

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1
```

O instalador:
- compila e copia `mz.exe` e `cobra.exe` para `%USERPROFILE%\.mz\bin`;
- acrescenta essa pasta ao PATH;
- instala a extensão do VS Code.

No fim, abre um terminal novo e recarrega o VS Code. Em Linux/macOS usa `sh install.sh`.

## Como rodar

### Um ficheiro

```powershell
mz run ola.mz                 # VM: arranca logo
mz run ola.mz --nativo        # traduz para Rust e compila (a 1.ª vez demora alguns segundos)
mz run ola.mz --rapido        # nativo sem verificar estouro de inteiros (igual a Rust release)
mz build ola.mz --nativo      # gera ola.exe nativo
mz check ola.mz               # só verifica erros
mz rust ola.mz                # mostra o código Rust gerado
```

### Um projeto

```powershell
mz new meu_app
cd meu_app
mz run            # compila (nativo) e executa
mz build          # gera meu_app.exe
```

```
meu_app/
  mz.toml          nome, opções e dependências Rust
  src/main.mz      código MZ
  src/nativo.rs    funções em Rust (extern fn)
  alvo/            compilação (gerada automaticamente)
```

### No VS Code

Ao abrir um ficheiro `.mz`, tens:
- cores para a sintaxe;
- erros sublinhados ao guardar;
- os botões ▶ (VM, `Ctrl+F5`) e 🚀 (nativo, `Ctrl+Shift+F5`) no canto superior direito.

Na paleta de comandos (`Ctrl+Shift+P`) há ainda: *MZ: Novo projeto*, *MZ: Ver código Rust gerado* e *MZ: Gerar executável nativo*.

## Usar bibliotecas Rust

1. Declara a crate no `mz.toml`, no mesmo formato do `Cargo.toml`:

```toml
[projeto]
nome = "meu_app"
principal = "src/main.mz"
verificar_estouro = true     # false = velocidade máxima

[dependencias]
fastrand = "2"
```

2. Escreve a função em `src/nativo.rs`:

```rust
pub fn dado() -> i64 { fastrand::i64(1..=6) }
pub fn maiusculas(s: &str) -> String { s.to_uppercase() }
pub fn soma(xs: &[i64]) -> i64 { xs.iter().sum() }
```

3. Declara-a e usa-a no MZ:

```rust
extern fn dado() -> int;
extern fn maiusculas(s: str) -> str;
extern fn soma(xs: [int]) -> int;

fn main() {
    print(maiusculas("maputo"), dado());
}
```

| MZ | Parâmetro em Rust | Retorno em Rust |
|---|---|---|
| `int` | `i64` | `i64` |
| `float` | `f64` | `f64` |
| `bool` | `bool` | `bool` |
| `str` | `&str` | `String` |
| `[int]` | `&[i64]` | `Vec<i64>` |

Se faltar alguma função em `nativo.rs`, o `mz` mostra a assinatura exata que tens de escrever. As `extern fn` só funcionam no modo nativo.

## Velocidade (fib(40), nesta máquina)

| Modo | Tempo |
|---|---|
| MZ na VM | ~13 300 ms |
| MZ `--nativo` (verifica estouro de inteiros) | ~535 ms |
| Rust com `overflow-checks` | ~490 ms |
| MZ `--rapido` | **~289 ms** |
| Rust puro (release) | **~287 ms** |

## A linguagem

```rust
fn fib(n: int) -> int {
    if n < 2 { return n; }
    return fib(n - 1) + fib(n - 2);
}

fn main() {
    let nome = "Maputo";               // tipo inferido (str)
    let mut total: int = 0;            // 'mut' para poder alterar
    for i in 0..10 { total += i; }
    let xs: [int] = [];                // array vazio precisa de tipo
    push(xs, fib(20));
    print(nome, total, xs);
}
```

**Tipos:** `int` (64 bits), `float`, `bool`, `str`, `[T]` (array), `void`.

**Funções embutidas:** `print`, `str`, `int`, `float`, `len`, `push`, `pop`, `input("pergunta")`, `sqrt`, `rand(n)`, `clock()` (milissegundos). Todas têm também nome em português: `escreve`, `texto`, `inteiro`, `real`, `tamanho`, `adiciona`, `remove`, `leia`, `raiz`, `aleatorio`, `relogio`.

**Palavras-chave em português:** `funcao seja se senao enquanto para em retorna pare continua verdadeiro falso externo`, e os tipos `inteiro real logico texto vazio`. Exemplo: [mz/examples/portugues.mz](mz/examples/portugues.mz).

## Jogo: Cobra

```powershell
cobra                              # depois de instalar
cargo run --release -p jogo        # a partir do código
```

Controlos: setas ou WASD para mover · P pausa · R recomeça · Q sai. Há também um jogo escrito em MZ: `mz run mz/examples/adivinha.mz`.

## Estrutura

```
mz/src/lexer.rs      texto -> tokens
mz/src/parser.rs     tokens -> árvore (AST)
mz/src/compiler.rs   verificação de tipos + bytecode
mz/src/vm.rs         máquina virtual
mz/src/codegen.rs    tradução MZ -> Rust (modo nativo)
mz/src/projeto.rs    mz.toml, extern fn, chamadas ao cargo
mz/runtime/mz_rt.rs  runtime incluído no código Rust gerado
mz/src/main.rs       ferramenta 'mz'
vscode-mz/           extensão do VS Code (empacotar.ps1 gera o .vsix)
jogo/src/main.rs     jogo Cobra (sem dependências)
```

## Nota sobre o Windows

Nesta máquina, o Visual Studio não tem o componente C++ (falta o `link.exe`). Por isso, o `rust-toolchain.toml` usa a toolchain **GNU** do Rust, e o instalador define `MZ_TOOLCHAIN` para que o modo nativo a use também. Se instalares o workload **"Desenvolvimento para desktop com C++"**, podes apagar o `rust-toolchain.toml` e a variável `MZ_TOOLCHAIN`.

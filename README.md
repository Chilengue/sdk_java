<div align="center">

# MZ

**Uma linguagem de programação pequena, com tipagem estática, feita em Rust e com palavras-chave em português ou inglês.**

![feito em Rust](https://img.shields.io/badge/feito%20em-Rust-orange)
![licença MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-blue)
![plataformas](https://img.shields.io/badge/plataformas-Windows%20%7C%20Linux%20%7C%20macOS-lightgrey)

</div>

```rust
fn fib(n: int) -> int {
    if n < 2 { return n; }
    return fib(n - 1) + fib(n - 2);
}

funcao main() {                        // português ou inglês, à escolha
    seja nome = "Maputo";              // tipo inferido: str
    para i em 0..10 {
        escreve(nome, i, fib(i));
    }
}
```

## Porquê MZ?

- **Tipagem estática e forte.** Os erros de tipo são detetados antes de o programa correr, com mensagens claras e a linha do erro.
- **Dois modos de execução:**
  - **Máquina virtual:** arranque instantâneo e pouca memória (16 bytes por valor, sem garbage collector).
  - **Nativo:** o MZ é traduzido para Rust e compilado com LTO. Fica **à mesma velocidade do Rust**.
- **Usa bibliotecas Rust.** Com `extern fn`, qualquer crate do crates.io fica disponível.
- **Ferramentas completas:** projetos (`mz.toml`), executáveis independentes e uma extensão para o VS Code com cores, erros no editor e botão ▶.
- **Pensada para quem fala português:** palavras-chave, funções e mensagens de erro em português.

```
erro: '+' com tipos incompatíveis: int e float (converta com int()/float()/str())
  --> prog.mz:3
   3 |     let y = x + 2.5;
```

## Instalação

Precisa do [Rust](https://rustup.rs).

```powershell
git clone https://github.com/<utilizador>/mz-lang.git
cd mz-lang

# Windows
powershell -ExecutionPolicy Bypass -File install.ps1

# Linux / macOS
sh install.sh
```

Isto instala os comandos `mz` e `cobra` em `~/.mz/bin`. No Windows, também instala a extensão do VS Code. Depois, abre um terminal novo e confirma com `mz version`.

> **Windows sem o C++ do Visual Studio?** Se aparecer `linker link.exe not found`, corre `rustup override set stable-x86_64-pc-windows-gnu` na pasta do repositório e volta a correr o instalador.

## Começar

```powershell
mz new meu_app
cd meu_app
mz run          # compila (nativo) e executa
mz build        # gera meu_app.exe
```

Um ficheiro solto também funciona:

```powershell
mz run ola.mz             # máquina virtual: arranca logo
mz run ola.mz --nativo    # traduz para Rust e compila
```

## Velocidade

fib(40), Windows 11, x86-64:

| | Tempo |
|---|---|
| MZ (máquina virtual) | 13 300 ms |
| MZ `--nativo` (verifica estouro de inteiros) | 535 ms |
| MZ `--rapido` | **289 ms** |
| Rust puro (`--release`) | **287 ms** |

## Usar bibliotecas Rust

```toml
# mz.toml
[dependencias]
argon2 = "0.5"
```

```rust
// src/nativo.rs
pub fn maiusculas(s: &str) -> String { s.to_uppercase() }
```

```rust
// src/main.mz
extern fn maiusculas(s: str) -> str;

fn main() {
    print(maiusculas("olá, moçambique"));
}
```

Os detalhes estão em [docs/rust.md](docs/rust.md).

## Exemplos

| | |
|---|---|
| [projetos/login](projetos/login) | **Sistema de login:** contas, senhas com Argon2, bloqueio após 3 tentativas |
| [mz/examples/primos.mz](mz/examples/primos.mz) | Crivo de Eratóstenes com arrays |
| [mz/examples/portugues.mz](mz/examples/portugues.mz) | Tudo escrito com palavras-chave em português |
| [mz/examples/adivinha.mz](mz/examples/adivinha.mz) | Jogo de adivinhar o número |
| [jogo/](jogo) | **Cobra:** jogo da cobrinha no terminal, em Rust |

## Documentação

- [Guia da linguagem](docs/guia.md): tipos, variáveis, funções, arrays, ciclos e funções embutidas
- [Comandos](docs/comandos.md): `mz run`, `build`, `check`, `new`…
- [Bibliotecas Rust e modo nativo](docs/rust.md)
- [Como o compilador funciona](docs/arquitetura.md)
- [Extensão do VS Code](vscode-mz/README.md)

## Estado do projeto

O MZ é jovem (versão 0.1). Já tem funções, recursão, `int`/`float`/`bool`/`str`, arrays, ciclos, ligação ao Rust e executáveis nativos.

Ainda **não** tem:
- estruturas ou classes;
- mapas (dicionários);
- importação entre ficheiros `.mz`;
- variáveis globais;
- closures.

Esta é a lista de trabalho para as próximas versões, e contribuições são bem-vindas.

## Licença

[MIT](LICENSE)

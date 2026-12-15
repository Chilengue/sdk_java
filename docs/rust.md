# Bibliotecas Rust e modo nativo

## Como funciona o modo nativo

Com `--nativo`, ou dentro de um projeto, o `mz`:

1. verifica o programa (sintaxe e tipos), tal como no modo normal;
2. traduz cada função MZ para uma função Rust (pode ver o resultado com `mz rust prog.mz`);
3. cria um projeto Cargo em `alvo/`, com o código gerado, um pequeno runtime (`mz_rt.rs`), o seu `nativo.rs` e as dependências do `mz.toml`;
4. compila com `cargo build --release`, usando LTO, `codegen-units = 1` e `panic = "abort"`.

O resultado é um executável normal, que não precisa do MZ instalado para correr.

A primeira compilação demora alguns segundos, ou mais se houver crates para descarregar. As seguintes são incrementais.

### Velocidade

Os inteiros MZ são verificados contra estouro. É o comportamento por omissão, e o erro indica a linha:

```
erro de execução: estouro de inteiro em 9223372036854775807 + 1
  --> linha 4
```

Isso custa algum tempo em código só com contas de inteiros (cerca de 10% face ao Rust com `overflow-checks`). Com `--rapido`, ou `verificar_estouro = false` no `mz.toml`, os inteiros dão a volta como no Rust em `--release`. Nesse modo, o desempenho mediu-se **igual ao do Rust escrito à mão** (fib(40): 289 ms contra 287 ms).

## Chamar Rust a partir do MZ

**1. Declare a função no MZ com `extern fn`.** Só a assinatura, terminada em `;`:

```rust
extern fn dado() -> int;
extern fn maiusculas(s: str) -> str;
extern fn soma(xs: [int]) -> int;
extern fn registar(msg: str);
```

**2. Implemente-a em `nativo.rs`,** na mesma pasta do ficheiro `.mz` principal (num projeto, `src/nativo.rs`). As funções têm de ser `pub` e ter o mesmo nome:

```rust
pub fn dado() -> i64 { fastrand::i64(1..=6) }
pub fn maiusculas(s: &str) -> String { s.to_uppercase() }
pub fn soma(xs: &[i64]) -> i64 { xs.iter().sum() }
pub fn registar(msg: &str) { eprintln!("[log] {}", msg); }
```

**3. Declare as crates** no `mz.toml`, em `[dependencias]`:

```toml
[dependencias]
fastrand = "2"
```

### Correspondência de tipos

| MZ | Parâmetro em Rust | Retorno em Rust |
|---|---|---|
| `int` | `i64` | `i64` |
| `float` | `f64` | `f64` |
| `bool` | `bool` | `bool` |
| `str` | `&str` | `String` |
| `[int]`, `[float]`, `[bool]` | `&[i64]`, `&[f64]`, `&[bool]` | `Vec<i64>`, … |
| `[str]` | `&[std::rc::Rc<str>]` | `Vec<std::rc::Rc<str>>` |
| `void` | | `()` |

Se `nativo.rs` não existir, ou lhe faltar uma função, o `mz` mostra a assinatura exata a escrever:

```
erro: src\nativo.rs não tem estas funções (declaradas com 'extern fn'):

pub fn soma(xs: &[i64]) -> i64 {
    todo!()
}
```

### Limitações

- As `extern fn` só funcionam no modo nativo. Na máquina virtual (`mz run prog.mz`), chamá-las dá um erro que explica isto.
- `nativo.rs` é um único módulo. Para organizar mais código Rust, use `mod` dentro dele (`#[path = "outro.rs"] mod outro;`) ou crie uma crate local e use-a como dependência: `minha_lib = { path = "../minha_lib" }`.

## Exemplo completo

O [projeto de login](../projetos/login) usa a crate `argon2` para guardar senhas com segurança e a API da consola do sistema para esconder a senha enquanto é escrita. A lógica (menus, validação, tentativas) está toda em MZ.

# Comandos do `mz`

## Ficheiros soltos

| Comando | O que faz |
|---|---|
| `mz run prog.mz` | Compila para bytecode e executa na máquina virtual. Arranque instantâneo. |
| `mz prog.mz` | O mesmo que `mz run prog.mz`. |
| `mz run prog.mz --nativo` | Traduz para Rust, compila com o `cargo` e executa. |
| `mz run prog.mz --rapido` | Como `--nativo`, mas sem verificar o estouro de inteiros (como o Rust em `--release`). |
| `mz build prog.mz [-o app]` | Gera um executável independente que contém a máquina virtual e o programa. |
| `mz build prog.mz --nativo [-o app]` | Gera um executável nativo otimizado. |
| `mz check prog.mz` | Só verifica a sintaxe e os tipos. |
| `mz dis prog.mz` | Mostra o bytecode gerado. |
| `mz rust prog.mz` | Mostra o código Rust gerado pelo modo nativo. |

## Projetos

Um projeto é uma pasta com um `mz.toml`. Os comandos sem ficheiro procuram o `mz.toml` na pasta atual e nas pastas acima. Os projetos usam sempre o modo nativo.

| Comando | O que faz |
|---|---|
| `mz new nome` | Cria `nome/` com `mz.toml`, `src/main.mz` e `src/nativo.rs`. |
| `mz run` | Compila e executa o projeto. |
| `mz run --rapido` | O mesmo, sem verificar o estouro de inteiros. |
| `mz build [-o app]` | Gera `nome.exe` (ou `nome`, em Linux/macOS) na pasta do projeto. |
| `mz check` | Verifica o ficheiro principal. |

### `mz.toml`

```toml
[projeto]
nome = "meu_app"              # nome do executável
principal = "src/main.mz"     # ficheiro de entrada
verificar_estouro = true      # false = como --rapido
# toolchain = "stable-x86_64-pc-windows-gnu"   # opcional

[dependencias]                # mesmo formato do [dependencies] do Cargo.toml
argon2 = "0.5"
serde = { version = "1", features = ["derive"] }
```

A compilação cria uma pasta `alvo/` com o projeto Rust gerado. Ela pode ser apagada a qualquer momento e não deve ir para o git.

## Outros

| Comando | O que faz |
|---|---|
| `mz version` | Mostra a versão. |
| `mz help` | Mostra a ajuda. |

## Variáveis de ambiente

| Variável | Efeito |
|---|---|
| `MZ_TOOLCHAIN` | Toolchain do Rust usada pelo modo nativo, por exemplo `stable-x86_64-pc-windows-gnu`. O `install.ps1` define-a quando é necessário. |

## Códigos de saída

| Código | Significado |
|---|---|
| `0` | sucesso |
| `1` | erro de compilação ou de execução |
| `2` | uso incorreto do comando |

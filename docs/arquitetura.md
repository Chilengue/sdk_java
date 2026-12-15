# Como o compilador funciona

O `mz` é escrito em Rust e não usa dependências externas.

```
                 ┌──────────┐   ┌──────────┐   ┌────────────────────────┐
  prog.mz ──────▶│  lexer   │──▶│  parser  │──▶│ compilador             │
                 │ lexer.rs │   │parser.rs │   │ compiler.rs            │
                 └──────────┘   └──────────┘   │ tipos + bytecode       │
                    tokens          AST        └───────────┬────────────┘
                                                           │
                              ┌────────────────────────────┴───────────┐
                              ▼                                        ▼
                     ┌─────────────────┐                     ┌──────────────────┐
                     │ máquina virtual │                     │ gerador de Rust  │
                     │ vm.rs           │                     │ codegen.rs       │
                     └─────────────────┘                     └────────┬─────────┘
                       mz run prog.mz                                 │ cargo
                                                                      ▼
                                                              executável nativo
```

| Ficheiro | Papel |
|---|---|
| [lexer.rs](../mz/src/lexer.rs) | Transforma o texto em tokens. Reconhece as palavras-chave em inglês e em português. |
| [parser.rs](../mz/src/parser.rs) | Descida recursiva: tokens → árvore sintática (AST), com precedência de operadores. |
| [ast.rs](../mz/src/ast.rs) | Definição da AST e dos tipos. |
| [compiler.rs](../mz/src/compiler.rs) | Verifica os tipos e gera o bytecode, numa só passagem por função. |
| [vm.rs](../mz/src/vm.rs) | Máquina virtual de pilha. |
| [codegen.rs](../mz/src/codegen.rs) | Traduz a AST (já verificada) para código Rust. |
| [mz_rt.rs](../mz/runtime/mz_rt.rs) | Runtime incluído no código Rust gerado: aritmética verificada, arrays e `print`. |
| [projeto.rs](../mz/src/projeto.rs) | Lê o `mz.toml`, gera o projeto Cargo em `alvo/` e chama o `cargo`. |
| [main.rs](../mz/src/main.rs) | A ferramenta de linha de comandos. |

## Verificação de tipos

O compilador primeiro recolhe as assinaturas de todas as funções; por isso, a ordem em que são declaradas não importa. Depois, compila cada função mantendo uma pilha de âmbitos com `(nome, posição, tipo, mutável)`.

Cada expressão devolve o seu tipo. Os operadores escolhem a instrução certa a partir dos tipos: `+` gera `AddI`, `AddF` ou `Concat`. Assim, a máquina virtual nunca precisa de verificar tipos enquanto o programa corre.

Os arrays vazios (`[]`) recebem o tipo pelo contexto: uma anotação no `let`, o parâmetro de uma função ou o tipo de retorno.

Para saber se uma função devolve sempre um valor, a regra é conservadora: um bloco "retorna" se tiver um `return`, ou um `if/else` em que os dois ramos retornam.

## Máquina virtual

- **Instruções:** um `enum` Rust com cerca de 45 variantes (`PushInt`, `Load`, `AddI`, `JumpIfFalse`, `Call`, …).
- **Valores:** um `enum` de 16 bytes. `str` é `Rc<str>` e `[T]` é `Rc<RefCell<Vec<Value>>>`. A memória é libertada por contagem de referências, sem pausas de garbage collector.
- **Variáveis locais:** posições fixas na pilha, calculadas durante a compilação. Não há procura por nome durante a execução.
- **Chamadas de funções:** usam uma pilha de *frames* própria, e não a do Rust. Por isso, recursão muito profunda dá um erro controlado em vez de rebentar o programa.

### `mz build` (modo VM)

O executável gerado é uma cópia do próprio `mz.exe`, com o código-fonte e uma marca (`MZPKG01`) acrescentados no fim. Ao arrancar, o `mz` verifica se tem essa marca e, se tiver, compila e corre o programa embutido. Compilar demora microssegundos.

## Modo nativo

O `codegen.rs` faz a correspondência direta:

| MZ | Rust gerado |
|---|---|
| `int`, `float`, `bool` | `i64`, `f64`, `bool` |
| `str` | `Rc<str>` |
| `[T]` | `Rc<RefCell<Vec<T>>>` |
| `a + b` (int) | `mz::add(a, b, linha)`: `checked_add` com erro que indica a linha |
| `a + b` (int, `--rapido`) | `a.wrapping_add(b)` |
| `for i in a..b` | `for v_i in a..b` |
| `xs[i]` | `mz::idx(&v_xs, i, linha)`, com verificação de limites |

Os nomes recebem um prefixo (`v_` para variáveis, `f_` para funções) para nunca colidirem com palavras reservadas do Rust. `main` corre numa thread com uma pilha de 256 MB, para aguentar recursão profunda.

# Guia da linguagem MZ

Um programa MZ é um ficheiro `.mz` com funções. A execução começa em `main`.

```rust
fn main() {
    print("Olá, mundo!");
}
```

Todas as palavras-chave têm uma versão em português, e as duas formas podem misturar-se no mesmo ficheiro (veja [Palavras-chave](#palavras-chave)).

## Comentários

```rust
// comentário de linha
/* comentário
   de bloco */
```

## Tipos

| Tipo | Português | Exemplo | Descrição |
|---|---|---|---|
| `int` | `inteiro` | `42`, `1_000_000` | inteiro de 64 bits com sinal |
| `float` | `real` | `3.14` | número de vírgula flutuante de 64 bits |
| `bool` | `logico` | `true`, `false` | verdadeiro / falso |
| `str` | `texto` | `"olá"` | texto UTF-8 imutável |
| `[T]` | | `[1, 2, 3]` | array de elementos do tipo `T` |
| `void` | `vazio` | | “sem valor” (funções que não devolvem nada) |

A tipagem é **forte**: o MZ nunca converte tipos sozinho.

```rust
let a = 5;
let b = 2.5;
let c = a + b;            // erro: int e float
let c = float(a) + b;     // ok: 7.5
let t = "n = " + str(a);  // ok: "n = 5"
```

Escapes em textos: `\n` (nova linha), `\t` (tabulação), `\"`, `\\`, `\0` e `\e` (ESC, para cores ANSI).

## Variáveis

```rust
let nome = "Ana";          // tipo inferido
let idade: int = 30;       // tipo explícito
let mut pontos = 0;        // mutável
pontos += 10;              // também: -=, *=, /=
```

- Sem `mut`, a variável não pode ser alterada.
- Uma variável pode ser **redeclarada** com `let` (sombreamento), inclusive com outro tipo.
- Cada variável só existe dentro do bloco `{ }` em que foi declarada.

## Operadores

| Operador | Tipos | Resultado |
|---|---|---|
| `+ - * /` | `int` com `int`, `float` com `float` | o mesmo tipo |
| `%` | `int` ou `float` | resto da divisão |
| `+` | `str` com `str` | concatenação |
| `== !=` | dois valores do mesmo tipo | `bool` (arrays comparam o conteúdo) |
| `< <= > >=` | `int` ou `float` | `bool` |
| `&& \|\| !` | `bool` | `bool` (`&&` e `\|\|` param cedo) |
| `-x` | `int` ou `float` | o mesmo tipo |

- A divisão de inteiros arredonda para zero (`7 / 2 == 3`).
- Dividir um `int` por zero, ou ultrapassar o limite do `int`, para o programa com um erro que indica a linha. Com `float`, dividir por zero dá `inf` (infinito), como em matemática de vírgula flutuante.

## Controlo de fluxo

```rust
if x > 10 {
    print("grande");
} else if x > 5 {
    print("médio");
} else {
    print("pequeno");
}

while x > 0 {
    x -= 1;
}

for i in 0..10 {           // 0, 1, …, 9 (o fim não entra)
    if i == 3 { continue; }
    if i == 8 { break; }
    print(i);
}
```

- As condições têm de ser `bool`: `if x { }` com `x: int` é um erro.
- O fim do intervalo do `for` é calculado uma só vez.
- A variável do `for` não pode ser alterada dentro do ciclo.

## Funções

```rust
fn area(largura: float, altura: float) -> float {
    return largura * altura;
}

fn saudar(nome: str) {               // sem "->": devolve void
    print("Olá,", nome);
}
```

- As funções podem ser declaradas em qualquer ordem, e a recursão é permitida.
- Uma função com tipo de retorno tem de fazer `return` **em todos os caminhos**; o compilador verifica isso.
- Os parâmetros não podem ser alterados. Para isso, copie o valor para uma variável `let mut`.
- `main` não recebe parâmetros nem devolve valor.

## Arrays

```rust
let xs = [10, 20, 30];        // [int]
let vazio: [str] = [];        // array vazio precisa do tipo
push(vazio, "a");
print(xs[0], len(xs));        // 10 3
xs[1] = 99;                   // alterar um elemento
let ultimo = pop(xs);         // remove e devolve 30
let grelha = [[1, 2], [3, 4]];
print(grelha[1][0]);          // 3
```

- Os índices começam em 0. Um índice fora dos limites para o programa com erro.
- **Os arrays são partilhados por referência:** passar um array a uma função, ou atribuí-lo a outra variável, não o copia. As alterações feitas lá veem-se cá.
- Os textos podem ser indexados: `"olá"[2]` devolve `"á"` (um `str` de 1 carácter).

## Funções embutidas

| Função | Português | Descrição |
|---|---|---|
| `print(a, b, …)` | `escreve` | escreve os valores separados por espaço, mais uma nova linha |
| `input()` / `input("pergunta")` | `leia` | lê uma linha do teclado (`str`) |
| `str(x)` | `texto` | converte qualquer valor em texto |
| `int(x)` | `inteiro` | converte `float` (corta a parte decimal) ou `str` |
| `float(x)` | `real` | converte `int` ou `str` |
| `len(x)` | `tamanho` | tamanho de um `str` (em caracteres) ou de um array |
| `push(arr, v)` | `adiciona` | junta `v` ao fim do array |
| `pop(arr)` | `remove` | remove e devolve o último elemento |
| `sqrt(x)` | `raiz` | raiz quadrada (`float`) |
| `rand(n)` | `aleatorio` | inteiro aleatório entre `0` e `n - 1` |
| `clock()` | `relogio` | milissegundos desde 1970 (útil para medir tempos) |

## Funções nativas (Rust)

```rust
extern fn maiusculas(s: str) -> str;
```

Uma `extern fn` declara uma função escrita em Rust, num ficheiro `nativo.rs`. As explicações estão em [rust.md](rust.md).

## Palavras-chave

| Inglês | Português |
|---|---|
| `fn` | `funcao` / `função` |
| `let` | `seja` |
| `mut` | `mut` |
| `if` / `else` | `se` / `senao` / `senão` |
| `while` | `enquanto` |
| `for` … `in` | `para` … `em` |
| `return` | `retorna` |
| `break` / `continue` | `pare` / `continua` |
| `true` / `false` | `verdadeiro` / `falso` |
| `extern` | `externo` |

## Erros

**Erros de compilação.** São detetados antes de o programa correr:
- tipos incompatíveis;
- variáveis ou funções que não existem;
- alterar uma variável sem `mut`;
- uma função que pode terminar sem `return`;
- número errado de argumentos;
- …

**Erros de execução.** Param o programa com uma mensagem e a linha:
- divisão de inteiros por zero;
- índice fora dos limites;
- estouro de inteiro;
- `pop` num array vazio;
- converter `"abc"` para `int`;
- recursão demasiado profunda.

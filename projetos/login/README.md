# Login em MZ

Sistema de login de linha de comandos, escrito em [MZ](../../README.md).

```
╔════════════════════════════╗
║   LOGIN · feito em MZ      ║
╚════════════════════════════╝

Utilizadores registados: 1
1) Entrar   2) Criar conta   0) Sair
> 1

== Entrar ==
Nome de utilizador: ana
Senha:
✗ nome ou senha errados. Tentativas restantes: 2
Senha:

✓ Bem-vindo, ana!

[ana]  1) Alterar senha   2) Terminar sessão
>
```

## Funcionalidades

- **Criar conta** com validação:
  - nome: 3 a 20 caracteres, só letras, números e `_`;
  - senha: pelo menos 8 caracteres, com letras e números, e diferente do nome.
- **Entrar**, com no máximo **3 tentativas**.
- **Alterar a senha**, o que exige a senha atual.
- **A senha não aparece no ecrã** enquanto é escrita.

## Segurança

| Medida | Como |
|---|---|
| As senhas nunca são guardadas | só se guarda o hash **Argon2id**, com um *salt* aleatório por conta |
| Não revela que contas existem | a mesma mensagem para nome errado e senha errada; um nome inexistente gasta o mesmo tempo a verificar |
| O ficheiro nunca fica meio escrito | ao alterar uma senha, escreve-se primeiro num ficheiro temporário, que depois substitui o original |

O ficheiro `utilizadores.txt` tem uma linha por conta:

```
ana:$argon2id$v=19$m=19456,t=2,p=1$oXiszQDn0jzTnaNoiri5+A$WXZIr2USOR6Am80H…
```

> Este é um projeto de demonstração. Uma aplicação real guardaria as contas numa base de dados e protegeria o ficheiro com permissões.

## Como está feito

| Ficheiro | Linguagem | Conteúdo |
|---|---|---|
| [src/main.mz](src/main.mz) | MZ | menus, validação de nome e senha, tentativas, sessão |
| [src/nativo.rs](src/nativo.rs) | Rust | Argon2, ficheiro de contas, ler a senha sem eco |
| [mz.toml](mz.toml) | | nome do projeto e dependências (`argon2`, `rand_core`) |

O MZ chama o Rust com `extern fn`:

```rust
extern fn verificar_senha(nome: str, senha: str) -> bool;   // main.mz
```

```rust
pub fn verificar_senha(nome: &str, senha: &str) -> bool { … } // nativo.rs
```

## Executar

Com o [SDK MZ](../../README.md#instalação) instalado:

```powershell
cd projetos/login
mz run          # compila e executa (a 1.ª vez descarrega as crates)
mz build        # gera login.exe
```

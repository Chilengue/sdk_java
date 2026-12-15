//! Analisador léxico: transforma o texto do programa em tokens.
use crate::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Int(i64),
    Float(f64),
    Str(String),
    Ident(String),
    // palavras-chave
    Fn,
    Let,
    Mut,
    If,
    Else,
    While,
    For,
    In,
    Return,
    True,
    False,
    Break,
    Continue,
    Extern,
    // símbolos
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Colon,
    Semi,
    Arrow,
    DotDot,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Assign,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Not,
    Eof,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let s = match self {
            Tok::Int(v) => return write!(f, "'{}'", v),
            Tok::Float(v) => return write!(f, "'{}'", v),
            Tok::Str(_) => "texto",
            Tok::Ident(s) => return write!(f, "'{}'", s),
            Tok::Fn => "'fn'",
            Tok::Let => "'let'",
            Tok::Mut => "'mut'",
            Tok::If => "'if'",
            Tok::Else => "'else'",
            Tok::While => "'while'",
            Tok::For => "'for'",
            Tok::In => "'in'",
            Tok::Return => "'return'",
            Tok::True => "'true'",
            Tok::False => "'false'",
            Tok::Break => "'break'",
            Tok::Continue => "'continue'",
            Tok::Extern => "'extern'",
            Tok::LParen => "'('",
            Tok::RParen => "')'",
            Tok::LBrace => "'{'",
            Tok::RBrace => "'}'",
            Tok::LBracket => "'['",
            Tok::RBracket => "']'",
            Tok::Comma => "','",
            Tok::Colon => "':'",
            Tok::Semi => "';'",
            Tok::Arrow => "'->'",
            Tok::DotDot => "'..'",
            Tok::Plus => "'+'",
            Tok::Minus => "'-'",
            Tok::Star => "'*'",
            Tok::Slash => "'/'",
            Tok::Percent => "'%'",
            Tok::Assign => "'='",
            Tok::PlusEq => "'+='",
            Tok::MinusEq => "'-='",
            Tok::StarEq => "'*='",
            Tok::SlashEq => "'/='",
            Tok::Eq => "'=='",
            Tok::Ne => "'!='",
            Tok::Lt => "'<'",
            Tok::Le => "'<='",
            Tok::Gt => "'>'",
            Tok::Ge => "'>='",
            Tok::And => "'&&'",
            Tok::Or => "'||'",
            Tok::Not => "'!'",
            Tok::Eof => "fim do arquivo",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tok: Tok,
    pub line: usize,
}

/// Palavras-chave em inglês e em português.
fn keyword(s: &str) -> Option<Tok> {
    Some(match s {
        "fn" | "funcao" | "função" => Tok::Fn,
        "let" | "seja" => Tok::Let,
        "mut" => Tok::Mut,
        "if" | "se" => Tok::If,
        "else" | "senao" | "senão" => Tok::Else,
        "while" | "enquanto" => Tok::While,
        "for" | "para" => Tok::For,
        "in" | "em" => Tok::In,
        "return" | "retorna" => Tok::Return,
        "true" | "verdadeiro" => Tok::True,
        "false" | "falso" => Tok::False,
        "break" | "pare" => Tok::Break,
        "continue" | "continua" => Tok::Continue,
        "extern" | "externo" => Tok::Extern,
        _ => return None,
    })
}

fn err<T>(line: usize, msg: impl Into<String>) -> Result<T, Error> {
    Err(Error { line, msg: msg.into() })
}

pub fn lex(src: &str) -> Result<Vec<Token>, Error> {
    // ignora o BOM UTF-8 que o Bloco de Notas/PowerShell põem no início
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let cs: Vec<char> = src.chars().collect();
    let n = cs.len();
    let mut i = 0;
    let mut line = 1usize;
    let mut out = Vec::with_capacity(n / 3);

    while i < n {
        let c = cs[i];
        if c == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // comentário de linha
        if c == '/' && i + 1 < n && cs[i + 1] == '/' {
            while i < n && cs[i] != '\n' {
                i += 1;
            }
            continue;
        }
        // comentário de bloco
        if c == '/' && i + 1 < n && cs[i + 1] == '*' {
            let start = line;
            i += 2;
            loop {
                if i + 1 >= n {
                    return err(start, "comentário /* não terminado");
                }
                if cs[i] == '\n' {
                    line += 1;
                }
                if cs[i] == '*' && cs[i + 1] == '/' {
                    i += 2;
                    break;
                }
                i += 1;
            }
            continue;
        }
        // números
        if c.is_ascii_digit() {
            let start = i;
            while i < n && (cs[i].is_ascii_digit() || cs[i] == '_') {
                i += 1;
            }
            let mut is_float = false;
            if i + 1 < n && cs[i] == '.' && cs[i + 1].is_ascii_digit() {
                is_float = true;
                i += 1;
                while i < n && (cs[i].is_ascii_digit() || cs[i] == '_') {
                    i += 1;
                }
            }
            let text: String = cs[start..i].iter().filter(|c| **c != '_').collect();
            let tok = if is_float {
                Tok::Float(text.parse().unwrap())
            } else {
                match text.parse::<i64>() {
                    Ok(v) => Tok::Int(v),
                    Err(_) => return err(line, format!("número inteiro grande demais: {}", text)),
                }
            };
            out.push(Token { tok, line });
            continue;
        }
        // texto
        if c == '"' {
            let start = line;
            i += 1;
            let mut s = String::new();
            loop {
                if i >= n {
                    return err(start, "texto (string) não terminado: falta '\"'");
                }
                let ch = cs[i];
                if ch == '"' {
                    i += 1;
                    break;
                }
                if ch == '\n' {
                    line += 1;
                }
                if ch == '\\' && i + 1 < n {
                    i += 1;
                    s.push(match cs[i] {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        '0' => '\0',
                        'e' => '\x1b',
                        '\\' => '\\',
                        '"' => '"',
                        other => return err(line, format!("escape inválido '\\{}'", other)),
                    });
                    i += 1;
                    continue;
                }
                s.push(ch);
                i += 1;
            }
            out.push(Token { tok: Tok::Str(s), line: start });
            continue;
        }
        // nomes e palavras-chave
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < n && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            let w: String = cs[start..i].iter().collect();
            let tok = keyword(&w).unwrap_or(Tok::Ident(w));
            out.push(Token { tok, line });
            continue;
        }
        // símbolos
        let next = if i + 1 < n { Some(cs[i + 1]) } else { None };
        let (tok, len) = match (c, next) {
            ('-', Some('>')) => (Tok::Arrow, 2),
            ('.', Some('.')) => (Tok::DotDot, 2),
            ('=', Some('=')) => (Tok::Eq, 2),
            ('!', Some('=')) => (Tok::Ne, 2),
            ('<', Some('=')) => (Tok::Le, 2),
            ('>', Some('=')) => (Tok::Ge, 2),
            ('&', Some('&')) => (Tok::And, 2),
            ('|', Some('|')) => (Tok::Or, 2),
            ('+', Some('=')) => (Tok::PlusEq, 2),
            ('-', Some('=')) => (Tok::MinusEq, 2),
            ('*', Some('=')) => (Tok::StarEq, 2),
            ('/', Some('=')) => (Tok::SlashEq, 2),
            ('(', _) => (Tok::LParen, 1),
            (')', _) => (Tok::RParen, 1),
            ('{', _) => (Tok::LBrace, 1),
            ('}', _) => (Tok::RBrace, 1),
            ('[', _) => (Tok::LBracket, 1),
            (']', _) => (Tok::RBracket, 1),
            (',', _) => (Tok::Comma, 1),
            (':', _) => (Tok::Colon, 1),
            (';', _) => (Tok::Semi, 1),
            ('+', _) => (Tok::Plus, 1),
            ('-', _) => (Tok::Minus, 1),
            ('*', _) => (Tok::Star, 1),
            ('/', _) => (Tok::Slash, 1),
            ('%', _) => (Tok::Percent, 1),
            ('=', _) => (Tok::Assign, 1),
            ('<', _) => (Tok::Lt, 1),
            ('>', _) => (Tok::Gt, 1),
            ('!', _) => (Tok::Not, 1),
            _ => return err(line, format!("caractere inesperado '{}'", c)),
        };
        out.push(Token { tok, line });
        i += len;
    }
    out.push(Token { tok: Tok::Eof, line });
    Ok(out)
}

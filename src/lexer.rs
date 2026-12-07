use crate::error::LexError;
use crate::token::{Token, TokenKind};

pub struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    column: usize,
}

impl Lexer {
    pub fn new(input: &str) -> Self {
        Self {
            chars: input.chars().collect(),
            pos: 0,
            line: 1,
            column: 1,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.pos + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let c = self.chars.get(self.pos).copied()?;
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(c)
    }

    /// Tokenize the whole input. Returns all tokens (with an Eof token at end),
    /// or all errors encountered (does not stop at first error).
    pub fn tokenize(&mut self) -> Result<Vec<Token>, Vec<LexError>> {
        let mut tokens = Vec::new();
        let mut errors = Vec::new();

        loop {
            match self.next_token() {
                Ok(Some(tok)) => tokens.push(tok),
                Ok(None) => break,
                Err(e) => errors.push(e),
            }
        }

        if errors.is_empty() {
            tokens.push(Token::new(TokenKind::Eof, self.line, self.column));
            Ok(tokens)
        } else {
            Err(errors)
        }
    }

    fn next_token(&mut self) -> Result<Option<Token>, LexError> {
        // Skip horizontal whitespace
        self.skip_trivia()?;

        let start_line = self.line;
        let start_col = self.column;

        let c = match self.peek() {
            Some(c) => c,
            None => return Ok(None),
        };

        // Newline is a meaningful token (statement separator)
        if c == '\n' {
            self.advance();
            return Ok(Some(Token::new(TokenKind::Newline, start_line, start_col)));
        }

        self.advance();

        let kind = match c {
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            ',' => TokenKind::Comma,
            ':' => TokenKind::Colon,
            ';' => TokenKind::Semicolon,
            '.' => {
                if self.peek() == Some('.') {
                    self.advance();
                    TokenKind::DotDot
                } else {
                    TokenKind::Dot
                }
            }
            '=' => TokenKind::Equal,
            '←' => TokenKind::Arrow,
            '<' => {
                match self.peek() {
                    Some('-') => { self.advance(); TokenKind::Arrow }
                    Some('>') => { self.advance(); TokenKind::NotEqual }
                    Some('=') => { self.advance(); TokenKind::LessEq }
                    _ => TokenKind::Less,
                }
            }
            '>' => {
                if self.peek() == Some('=') {
                    self.advance();
                    TokenKind::GreaterEq
                } else {
                    TokenKind::Greater
                }
            }
            '\'' => self.lex_char(start_line, start_col)?,
            '"' => self.lex_string(start_line, start_col)?,
            '@' => TokenKind::Var,
            c if c.is_ascii_digit() => self.lex_number(c, start_line, start_col)?,
            c if c.is_alphabetic() || c == '_' => self.lex_word(c),
            c => return Err(LexError::UnexpectedChar(c, start_line, start_col)),
        };

        Ok(Some(Token::new(kind, start_line, start_col)))
    }

    fn lex_char(&mut self, line: usize, col: usize) -> Result<TokenKind, LexError> {
        let mut s = String::new();
        loop {
            match self.advance() {
                None => return Err(LexError::UnterminatedString(line, col)),
                Some('\'') => break,
                Some('\n') => return Err(LexError::UnterminatedString(line, col)),
                Some(c) => s.push(c),
            }
        }
        Ok(TokenKind::Str(s))
    }

    fn lex_string(&mut self, line: usize, col: usize) -> Result<TokenKind, LexError> {
        let mut s = String::new();
        loop {
            match self.advance() {
                None => return Err(LexError::UnterminatedString(line, col)),
                Some('"') => break,
                Some('\n') => return Err(LexError::UnterminatedString(line, col)),
                Some('\\') => match self.advance() {
                    Some('"')  => s.push('"'),
                    Some('\'') => s.push('\''),
                    Some('\\') => s.push('\\'),
                    Some('n')  => s.push('\n'),
                    Some('t')  => s.push('\t'),
                    Some(c)    => {
                        // Unknown escape — keep the backslash and the char
                        s.push('\\');
                        s.push(c);
                    }
                    None => return Err(LexError::UnterminatedString(line, col)),
                },
                Some(c) => s.push(c),
            }
        }
        Ok(TokenKind::Str(s))
    }

    fn lex_number(&mut self, first: char, line: usize, col: usize) -> Result<TokenKind, LexError> {
        let mut s = String::new();
        s.push(first);

        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                s.push(c);
                self.advance();
            } else {
                break;
            }
        }

        let mut is_real = false;
        if self.peek() == Some('.') && self.peek_next().map_or(false, |c| c.is_ascii_digit()) {
            is_real = true;
            s.push('.');
            self.advance();
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    s.push(c);
                    self.advance();
                } else {
                    break;
                }
            }
        }

        if is_real {
            s.parse::<f64>()
                .map(TokenKind::Real)
                .map_err(|_| LexError::InvalidNumber(s.clone(), line, col))
        } else {
            s.parse::<i64>()
                .map(TokenKind::Integer)
                .map_err(|_| LexError::InvalidNumber(s.clone(), line, col))
        }
    }

    fn lex_word(&mut self, first: char) -> TokenKind {
        let mut s = String::new();
        s.push(first);

        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || c == '_' || c == '\'' {
                s.push(c);
                self.advance();
            } else {
                break;
            }
        }

        keyword(&s).unwrap_or(TokenKind::Ident(s))
    }


    fn skip_trivia(&mut self) -> Result<(), LexError> {
        loop {
            match self.peek() {
                Some(' ') | Some('\t') | Some('\r') => {
                    self.advance();
                }
                Some('/') if self.peek_next() == Some('/') => {
                    self.advance();
                    self.advance();
                    // Stop before the newline — newline is a real token
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.advance();
                    }
                }
                Some('/') if self.peek_next() == Some('*') => {
                    let start_line = self.line;
                    let start_col = self.column;
                    self.advance();
                    self.advance();
                    loop {
                        match self.advance() {
                            None => return Err(LexError::UnterminatedComment(start_line, start_col)),
                            Some('*') if self.peek() == Some('/') => {
                                self.advance();
                                break;
                            }
                            _ => {}
                        }
                    }
                }
                Some('{') => {
                    let start_line = self.line;
                    let start_col = self.column;
                    self.advance();
                    loop {
                        match self.advance() {
                            None => return Err(LexError::UnterminatedComment(start_line, start_col)),
                            Some('}') => break,
                            _ => {}
                        }
                    }
                }
                _ => break,
            }
        }
        Ok(())
    }
}

/// Normalize a word for keyword comparison: lowercase + strip French diacritics.
fn normalize(word: &str) -> String {
    word.to_lowercase()
        .replace('à', "a").replace('â', "a").replace('ä', "a")
        .replace('é', "e").replace('è', "e").replace('ê', "e").replace('ë', "e")
        .replace('î', "i").replace('ï', "i")
        .replace('ô', "o").replace('ö', "o")
        .replace('ù', "u").replace('û', "u").replace('ü', "u")
        .replace('ç', "c").replace('\'', "")
}

fn keyword(word: &str) -> Option<TokenKind> {
    Some(match normalize(word).as_str() {
        "algorithme" => TokenKind::Algorithme,
        "debut"      => TokenKind::Debut,
        "fin"        => TokenKind::Fin,
        "variables"  | "variable"            => TokenKind::Variables,
        "constante"  | "constantes"          => TokenKind::Constante,
        "types"      | "type"                => TokenKind::Type,
        "enregistrement" | "enregistrements" => TokenKind::Enregistrement,
        "si"         => TokenKind::Si,
        "alors"      => TokenKind::Alors,
        "sinon"      => TokenKind::Sinon,
        "finsi"      => TokenKind::FinSi,
        "pour"       => TokenKind::Pour,
        "de"         => TokenKind::De,
        "a"          => TokenKind::A,
        "faire"      => TokenKind::Faire,
        "finpour"    => TokenKind::FinPour,
        "tantque"    => TokenKind::TantQue,
        "fintantque" => TokenKind::FinTantQue,
        "repeter"    => TokenKind::Repeter,
        "jusqua"     => TokenKind::JusquA,
        "selon"      => TokenKind::Selon,
        "cas"        => TokenKind::Cas,
        "finselon"   => TokenKind::FinSelon,
        "fonction"   => TokenKind::Fonction,
        "procedure"  => TokenKind::Procedure,
        "fonctions"  => TokenKind::Fonctions,
        "procedures" => TokenKind::Procedures,
        "var"        => TokenKind::Var,
        "retourner"  => TokenKind::Retourner,
        "ecrire"     => TokenKind::Ecrire,
        "lire"       => TokenKind::Lire,
        "entier"     => TokenKind::Entier,
        "reel"       => TokenKind::Reel,
        "chaine"     => TokenKind::Chaine,
        "booleen"    => TokenKind::Booleen,
        "tableau"    => TokenKind::Tableau,
        "vrai"       => TokenKind::Vrai,
        "faux"       => TokenKind::Faux,
        "et"         => TokenKind::Et,
        "ou"         => TokenKind::Ou,
        "non"        => TokenKind::Non,
        "mod"        => TokenKind::Mod,
        "div"        => TokenKind::Div,
        _ => return None,
    })
}

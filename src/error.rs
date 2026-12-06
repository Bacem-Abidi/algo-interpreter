use std::fmt;

#[derive(Debug)]
pub enum LexError {
    UnexpectedChar(char, usize, usize),
    UnterminatedString(usize, usize),
    InvalidNumber(String, usize, usize),
    UnterminatedComment(usize, usize),
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LexError::UnexpectedChar(c, l, col) =>
                write!(f, "caractère inattendu '{}' à la ligne {}, colonne {}", c, l, col),
            LexError::UnterminatedString(l, col) =>
                write!(f, "chaîne non terminée à la ligne {}, colonne {}", l, col),
            LexError::InvalidNumber(s, l, col) =>
                write!(f, "nombre invalide '{}' à la ligne {}, colonne {}", s, l, col),
            LexError::UnterminatedComment(l, c) =>
                write!(f, "commentaire non terminé à la ligne {}, colonne {}", l, c),
        }
    }
}

impl std::error::Error for LexError {}

use crate::token::Token;

#[derive(Debug)]
pub struct ParseError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

impl ParseError {
    pub fn unexpected(tok: &Token, expected: &str) -> Self {
        Self {
            message: format!(
                "attendu : {}, trouvé : {}",
                expected,
                tok.kind.label()
            ),
            line: tok.line,
            column: tok.column,
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ligne {}, colonne {} : {}",
            self.line, self.column, self.message
        )
    }
}

impl std::error::Error for ParseError {}

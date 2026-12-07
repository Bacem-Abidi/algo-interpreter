#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Literals
    Integer(i64),
    Real(f64),
    Str(String),
    Ident(String),

    // Keywords — Tunisian Algo
    Algorithme,
    Debut, Fin, Variables, Enregistrement, Constante,
    Type, Types,
    Si, Alors, Sinon, FinSi,
    Pour, De, A, Faire, FinPour,
    TantQue, FinTantQue,
    Repeter, JusquA,
    Selon, Cas, FinSelon,
    Fonction, Procedure, Retourner,
    Fonctions, Procedures, Var,
    Ecrire, Lire,
    Entier, Reel, Chaine, Booleen, Tableau,
    Vrai, Faux,
    Et, Ou, Non,
    Mod, Div,

    // Operators
    Plus, Minus, Star, Slash,
    Equal, NotEqual, Less, Greater, LessEq, GreaterEq,
    Arrow, // <-

    // Punctuation
    LParen, RParen, LBracket, RBracket,
    Comma, Colon, Semicolon, Dot, DotDot,

    Newline,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub column: usize,
}

impl Token {
    pub fn new(kind: TokenKind, line: usize, column: usize) -> Self {
        Self { kind, line, column }
    }
}

impl TokenKind {
    /// Human-readable label used by the parser/errors later.
    pub fn label(&self) -> String {
        match self {
            TokenKind::Integer(n) => format!("entier `{}`", n),
            TokenKind::Real(n) => format!("réel `{}`", n),
            TokenKind::Str(s) => format!("chaîne \"{}\"", s),
            TokenKind::Ident(s) => format!("identifiant `{}`", s),
            other => format!("{:?}", other),
        }
    }
}

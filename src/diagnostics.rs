use ariadne::{Color, Config, IndexType, Label, Report, ReportKind, Source};

use crate::checker::SemanticError;
use crate::error::{LexError, ParseError};

/// Convert 1-indexed (line, column) to a byte offset in `source`.
/// Column counts **characters**, not bytes (matches our lexer).
pub fn offset_of(source: &str, line: usize, column: usize) -> Option<usize> {
    let mut current_line = 1;
    let mut current_col = 1;
    for (byte_idx, ch) in source.char_indices() {
        if current_line == line && current_col == column {
            return Some(byte_idx);
        }
        if ch == '\n' {
            current_line += 1;
            current_col = 1;
        } else {
            current_col += 1;
        }
    }
    if current_line == line && current_col == column {
        Some(source.len())
    } else {
        None
    }
}

/// Extend the span to cover the rest of the identifier starting at (line, col).
/// Useful for highlighting `undeclared_var` as a whole instead of just the `u`.
fn identifier_span(source: &str, offset: usize) -> std::ops::Range<usize> {
    let bytes = source.as_bytes();
    let mut end = offset;
    while end < bytes.len() {
        let ch = source[end..].chars().next().unwrap_or('\0');
        if ch.is_alphanumeric() || ch == '_' || ch == '\'' {
            end += ch.len_utf8();
        } else {
            break;
        }
    }
    if end == offset {
        offset..offset.saturating_add(1)
    } else {
        offset..end
    }
}

fn config() -> Config {
    Config::default()
        .with_index_type(IndexType::Byte)
        .with_color(true)
}

// ---------- Lexer errors ----------

pub fn print_lex_errors(source: &str, filename: &str, errors: &[LexError]) {
    for err in errors {
        let (line, column, message) = match err {
            LexError::UnexpectedChar(c, l, col) => {
                (*l, *col, format!("caractère inattendu `{}`", c))
            }
            LexError::UnterminatedString(l, col) => {
                (*l, *col, "chaîne non terminée".to_string())
            }
            LexError::InvalidNumber(s, l, col) => {
                (*l, *col, format!("nombre invalide `{}`", s))
            }
            LexError::UnterminatedComment(l, col) => {
                (*l, *col, "commentaire non terminé".to_string())
            }
        };

        let offset = offset_of(source, line, column).unwrap_or(0);
        let span = identifier_span(source, offset);

        let _ = Report::build(ReportKind::Error, (filename, span.clone()))
            .with_config(config())
            .with_code("L001")
            .with_message(format!("erreur lexicale : {}", message))
            .with_label(
                Label::new((filename, span))
                    .with_message("ici")
                    .with_color(Color::Red),
            )
            .with_note(format!(
                "à la ligne {}, colonne {}",
                line, column
            ))
            .finish()
            .eprint((filename, Source::from(source)));
    }
}

// ---------- Parser errors ----------

pub fn print_parse_error(source: &str, filename: &str, err: &ParseError) {
    let offset = offset_of(source, err.line, err.column).unwrap_or(0);
    let span = identifier_span(source, offset);

    let _ = Report::build(ReportKind::Error, (filename, span.clone()))
        .with_config(config())
        .with_code("P001")
        .with_message(format!("erreur syntaxique : {}", err.message))
        .with_label(
            Label::new((filename, span))
                .with_message("ici")
                .with_color(Color::Red),
        )
        .with_note(format!(
            "à la ligne {}, colonne {}",
            err.line, err.column
        ))
        .finish()
        .eprint((filename, Source::from(source)));
}

// ---------- Semantic errors ----------

pub fn print_semantic_errors(source: &str, filename: &str, errors: &[SemanticError]) {
    if errors.is_empty() {
        return;
    }

    // Summary line first (so students see the count even if the output scrolls)
    eprintln!(
        "✗ {} erreur{} sémantique{} détectée{}",
        errors.len(),
        if errors.len() > 1 { "s" } else { "" },
        if errors.len() > 1 { "s" } else { "" },
        if errors.len() > 1 { "s" } else { "" },
    );
    eprintln!();

    for err in errors {
        let offset = offset_of(source, err.line, err.column).unwrap_or(0);
        let span = identifier_span(source, offset);

        let _ = Report::build(ReportKind::Error, (filename, span.clone()))
            .with_config(config())
            .with_code("S001")
            .with_message(&err.message)
            .with_label(
                Label::new((filename, span))
                    .with_message(&err.message)
                    .with_color(Color::Red),
            )
            .with_note(format!(
                "à la ligne {}, colonne {}",
                err.line, err.column
            ))
            .finish()
            .eprint((filename, Source::from(source)));
    }
}

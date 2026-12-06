use std::io::{self, BufRead, Write};
use std::process::ExitCode;

use crate::interpreter::Interpreter;
use crate::lexer::Lexer;
use crate::parser::{Parser, ReplInput};
use crate::token::TokenKind;

pub fn run() -> ExitCode {
    println!("AT# v0.1.0 — Interpréteur d'algorithmique tunisienne");
    println!("Tapez :help pour l'aide, :quit pour quitter.");
    println!();

    let mut interp = Interpreter::with_io(
        Box::new(io::empty()),
        Box::new(io::stdout()),
    );

    let stdin = io::stdin();
    let mut line = String::new();

    loop {
        print!("at#> ");
        io::stdout().flush().ok();

        line.clear();
        if stdin.lock().read_line(&mut line).is_err() {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if trimmed.starts_with(':') {
            match handle_command(trimmed, &mut interp) {
                CommandResult::Quit => break,
                CommandResult::Ok => continue,
                CommandResult::Error(msg) => {
                    eprintln!("{}", msg);
                    continue;
                }
            }
        }

        // Multi-line block?
        let source = if starts_block(trimmed) {
            read_continuation(&stdin, trimmed)
        } else {
            trimmed.to_string()
        };

        // Lex
        let tokens = match Lexer::new(&source).tokenize() {
            Ok(t) => t,
            Err(errs) => {
                for e in errs {
                    eprintln!("erreur lexicale : {}", e);
                }
                continue;
            }
        };

        // Function/procedure definition?
        let is_decl = matches!(
            tokens.first().map(|t| &t.kind),
            Some(TokenKind::Fonction) | Some(TokenKind::Procedure)
        );
        if is_decl {
            let mut parser = Parser::new(tokens);
            match parser.parse_repl_function() {
                Ok(f) => {
                    let kind = if f.return_type.is_some() { "fonction" } else { "procédure" };
                    let name = f.name.clone();
                    interp.register_function(f);
                    println!("{} `{}` définie", kind, name);
                }
                Err(e) => eprintln!("erreur syntaxique : {}", e),
            }
            continue;
        }

        // Declaration / statement / expression
        let mut parser = Parser::new(tokens);
        let input = match parser.parse_repl() {
            Ok(i) => i,
            Err(e) => {
                eprintln!("erreur syntaxique : {}", e);
                continue;
            }
        };

        match input {
            ReplInput::Declaration(name, ty_ref) => {
                match interp.resolve_repl_type(&ty_ref, 1, 1) {
                    Ok(ty) => {
                        let ty_name = ty.name();
                        interp.declare_var(&name, ty);
                        println!("{} : {}", name, ty_name);
                    }
                    Err(e) => eprintln!("erreur : {}", e),
                }
            }
            ReplInput::Expr(expr) => match interp.evaluate_expr(&expr) {
                Ok(v) => println!("{}", v),
                Err(e) => eprintln!("erreur d'exécution : {}", e),
            },
            ReplInput::Stmt(stmt) => {
                if let Err(e) = interp.execute_statement(&stmt) {
                    eprintln!("erreur d'exécution : {}", e);
                }
            }
        }
    }

    ExitCode::SUCCESS
}

enum CommandResult {
    Quit,
    Ok,
    Error(String),
}

fn handle_command(cmd: &str, interp: &mut Interpreter) -> CommandResult {
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    match parts.first().copied() {
        Some(":quit") | Some(":q") | Some(":exit") => CommandResult::Quit,
        Some(":help") | Some(":h") => {
            print_help();
            CommandResult::Ok
        }
        Some(":reset") => {
            interp.reset();
            println!("État réinitialisé.");
            CommandResult::Ok
        }
        Some(":vars") => {
            let vars = interp.globals_snapshot();
            if vars.is_empty() {
                println!("(aucune variable)");
            } else {
                for (name, ty, val) in vars {
                    println!("  {} : {} = {}", name, ty.name(), val);
                }
            }
            CommandResult::Ok
        }
        _ => CommandResult::Error(format!("commande inconnue : {} (essayez :help)", cmd)),
    }
}

fn print_help() {
    println!("Commandes :");
    println!("  :help, :h          Affiche cette aide");
    println!("  :quit, :q, :exit   Quitte le REPL");
    println!("  :reset             Réinitialise toutes les variables");
    println!("  :vars              Liste les variables déclarées");
    println!();
    println!("Saisie :");
    println!("  x : Entier              Déclare une variable");
    println!("  x <- 5                  Affectation");
    println!("  Ecrire(x)               Instruction");
    println!("  x * 2 + 1               Expression (évaluée et affichée)");
    println!("  Si x > 0 Alors ... FinSi Bloc multi-lignes");
    println!("  Fonction F()... Fin     Définit une fonction");
}

fn starts_block(line: &str) -> bool {
    let tokens = match Lexer::new(line).tokenize() {
        Ok(t) => t,
        Err(_) => return false,
    };
    matches!(
        tokens.first().map(|t| &t.kind),
        Some(TokenKind::Si)
            | Some(TokenKind::Pour)
            | Some(TokenKind::TantQue)
            | Some(TokenKind::Repeter)
            | Some(TokenKind::Selon)
            | Some(TokenKind::Fonction)
            | Some(TokenKind::Procedure)
    )
}

fn read_continuation(stdin: &io::Stdin, first_line: &str) -> String {
    let mut source = first_line.to_string();
    let mut depth = 1i32;
    let mut buf = String::new();

    while depth > 0 {
        print!("..> ");
        io::stdout().flush().ok();
        buf.clear();
        if stdin.lock().read_line(&mut buf).is_err() {
            break;
        }
        source.push('\n');
        source.push_str(&buf);
        depth += count_block_delta(&buf);
    }
    source
}

fn count_block_delta(line: &str) -> i32 {
    let tokens = match Lexer::new(line).tokenize() {
        Ok(t) => t,
        Err(_) => return 0,
    };
    let mut delta = 0;
    let mut prev_was_sinon = false;
    for tok in &tokens {
        match &tok.kind {
            TokenKind::Si if !prev_was_sinon => delta += 1,
            TokenKind::Si => {} // `Sinon Si` — not a new block
            TokenKind::Pour
            | TokenKind::TantQue
            | TokenKind::Repeter
            | TokenKind::Selon
            | TokenKind::Fonction
            | TokenKind::Procedure => delta += 1,
            TokenKind::FinSi
            | TokenKind::FinPour
            | TokenKind::FinTantQue
            | TokenKind::FinSelon
            | TokenKind::Fin => delta -= 1,
            TokenKind::JusquA => delta -= 1,
            _ => {}
        }
        prev_was_sinon = matches!(&tok.kind, TokenKind::Sinon);
    }
    delta
}

use std::env;
use std::fs;
use std::process::ExitCode;

use atsharp::checker::Checker;
use atsharp::interpreter::Interpreter;
use atsharp::lexer::Lexer;
use atsharp::parser::Parser;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        return atsharp::repl::run();
    }

    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("atsharp {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    if args[1] == "--help" || args[1] == "-h" {
        print_usage();
        return ExitCode::SUCCESS;
    }

    let path = &args[1];
    let dump_tokens = args.iter().any(|a| a == "--lex");
    let dump_ast = args.iter().any(|a| a == "--ast");
    let check_only = args.iter().any(|a| a == "--check");

    let source = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Impossible de lire '{}': {}", path, e);
            return ExitCode::FAILURE;
        }
    };

    let tokens = match Lexer::new(&source).tokenize() {
        Ok(t) => t,
        Err(errors) => {
            for e in errors {
                eprintln!("erreur lexicale : {}", e);
            }
            return ExitCode::FAILURE;
        }
    };

    if dump_tokens {
        for tok in &tokens {
            println!("{:>3}:{:<3}  {:?}", tok.line, tok.column, tok.kind);
        }
        return ExitCode::SUCCESS;
    }

    let program = match Parser::new(tokens).parse() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("erreur syntaxique : {}", e);
            return ExitCode::FAILURE;
        }
    };

    let errors = Checker::new().check(&program);
    if !errors.is_empty() {
        eprintln!(
            "✗ {} erreur{} sémantique{} détectée{}",
            errors.len(),
            if errors.len() > 1 { "s" } else { "" },
            if errors.len() > 1 { "s" } else { "" },
            if errors.len() > 1 { "s" } else { "" },
        );
        eprintln!();
        for e in &errors {
            eprintln!("  {}", e);
        }
        return ExitCode::FAILURE;
    }

    if dump_ast {
        println!("{:#?}", program);
    }

    if check_only {
        println!("✓ Programme valide : {}", path);
        if let Some(algo) = &program.algorithm {
            println!(
                "  Nom          : {}",
                algo.name.as_deref().unwrap_or("(anonyme)")
            );
            println!(
                "  Variables    : {}",
                algo.variables.iter().map(|d| d.names.len()).sum::<usize>()
            );
            println!("  Instructions : {}", algo.body.len());
        }
        println!("  Fonctions    : {}", program.functions.len());
        return ExitCode::SUCCESS;
    }

    // Interpret
    match Interpreter::new().run(&program) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erreur d'exécution : {}", e);
            ExitCode::FAILURE
        }
    }
}

fn print_usage() {
    eprintln!("Usage :");
    eprintln!("  atsharp                    Lance le REPL interactif");
    eprintln!("  atsharp <fichier.algo>     Exécute un fichier");
    eprintln!();
    eprintln!("Options :");
    eprintln!("  --lex        Affiche les tokens (debug)");
    eprintln!("  --ast        Affiche l'arbre syntaxique (debug)");
    eprintln!("  --check      Vérifie sans exécuter");
    eprintln!("  -h, --help   Affiche cette aide");
}

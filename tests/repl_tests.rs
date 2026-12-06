use std::io::Write;
use std::process::{Command, Stdio};

fn run_repl(input: &str) -> (String, String, i32) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_atsharp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn binary");

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    drop(child.stdin.take());

    let out = child.wait_with_output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn repl_evaluates_expression() {
    let (out, _err, _code) = run_repl("1 + 2\n:q\n");
    assert!(out.contains("3"), "got: {}", out);
}

#[test]
fn repl_declares_and_persists_variable() {
    let input = "x : Entier\nx <- 5\nx + 3\n:vars\n:q\n";
    let (out, _err, _code) = run_repl(input);
    assert!(out.contains("x : Entier"), "declaration missing: {}", out);
    // `x + 3` producing `8` proves x == 5 persisted
    assert!(out.contains("8"), "expression not evaluated: {}", out);
    // `:vars` shows the current value
    assert!(
        out.contains("x : Entier = 5"),
        ":vars should show x = 5, got: {}",
        out
    );
}

#[test]
fn repl_vars_command() {
    let input = "x : Entier\ny : Réel\nx <- 7\n:vars\n:q\n";
    let (out, _err, _code) = run_repl(input);
    assert!(out.contains("x : Entier = 7"), "vars missing: {}", out);
    assert!(out.contains("y : Réel = 0.0"), "vars missing: {}", out);
}

#[test]
fn repl_reset_clears_variables() {
    let input = "x : Entier\nx <- 5\n:reset\nx + 1\n:q\n";
    let (out, err, _code) = run_repl(input);
    assert!(out.contains("État réinitialisé"), "reset missing: {}", out);
    assert!(
        err.contains("non initialisée") || err.contains("non déclarée"),
        "expected runtime error after reset, got: {}",
        err
    );
}

#[test]
fn repl_multiline_if() {
    let input = "x : Entier\nx <- 5\nSi x > 3 Alors\n  Ecrire(\"grand\")\nSinon\n  Ecrire(\"petit\")\nFinSi\n:q\n";
    let (out, _err, _code) = run_repl(input);
    assert!(out.contains("grand"), "multi-line if failed: {}", out);
}

#[test]
fn repl_multiline_for() {
    let input = "i : Entier\nPour i De 1 A 3 Faire\n  Ecrire(i)\nFinPour\n:q\n";
    let (out, _err, _code) = run_repl(input);
    assert!(out.contains("1\n2\n3"), "for loop failed: {}", out);
}

#[test]
fn repl_defines_function() {
    let input = "Fonction Double(x : Entier) : Entier\nDébut\n  Retourner x * 2\nFin\nDouble(21)\n:q\n";
    let (out, _err, _code) = run_repl(input);
    assert!(out.contains("fonction"), "function not registered: {}", out);
    assert!(out.contains("42"), "function call failed: {}", out);
}

#[test]
fn repl_unknown_command() {
    let (_out, err, _code) = run_repl(":wat\n:q\n");
    assert!(err.contains("commande inconnue"), "got: {}", err);
}

#[test]
fn repl_expression_with_builtin() {
    let (out, _err, _code) = run_repl("Longueur(\"Bonjour\")\n:q\n");
    assert!(out.contains("7"), "builtin in REPL failed: {}", out);
}

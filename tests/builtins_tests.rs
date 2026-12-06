use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn run_bin(source: &str, stdin_input: &str) -> (String, String, i32) {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let path = std::env::temp_dir().join(format!("atsharp_bi_{}.algo", nanos));
    fs::write(&path, source).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_atsharp"))
        .arg(&path)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().unwrap();
    child.stdin.as_mut().unwrap().write_all(stdin_input.as_bytes()).unwrap();
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    fs::remove_file(&path).ok();
    (
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn longueur_and_trouve() {
    let src = r#"
ALGORITHME T
VARIABLE
    s : Chaîne
DEBUT
    s <- "Bonjour"
    ECRIRE(Longueur(s))
    ECRIRE(Trouve(s, "jour"))
    ECRIRE(Trouve(s, "xyz"))
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "7\n4\n0\n");
}

#[test]
fn concatener_mutates_first_arg() {
    let src = r#"
ALGORITHME T
VARIABLE
    a, b : Chaîne
DEBUT
    a <- "Bon"
    b <- "jour"
    Concaténer(a, b)
    ECRIRE(a)
    ECRIRE(b)
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    // a muté ; b inchangé (conforme PDF)
    assert_eq!(out, "Bonjour\njour\n");
}

#[test]
fn sous_chaine_both_forms() {
    let src = r#"
ALGORITHME T
VARIABLE
    ch, out : Chaîne
DEBUT
    ch <- "Bonjour"
    Sous_Chaîne(ch, out, 4)
    ECRIRE(out)
    Sous_Chaîne(ch, out, 1, 3)
    ECRIRE(out)
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "jour\nBon\n");
}

#[test]
fn case_and_accent_insensitive() {
    let src = r#"
ALGORITHME T
VARIABLE
    s : Chaîne
DEBUT
    s <- "Hello"
    ECRIRE(LONGUEUR(s))
    ECRIRE(Longueur(s))
    ECRIRE(longueur(s))
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "5\n5\n5\n");
}

#[test]
fn numeric_builtins() {
    let src = r#"
ALGORITHME T
DEBUT
    ECRIRE(Abs(-5))
    ECRIRE(Abs(-3.14))
    ECRIRE(Racine(16))
    ECRIRE(Arrondi(3.7))
    ECRIRE(Ent(3.7))
    ECRIRE(Puissance(2, 10))
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "5\n3.14\n4.0\n4\n3\n1024.0\n");
}

#[test]
fn valeur_and_convch() {
    let src = r#"
ALGORITHME T
VARIABLE
    s : Chaîne
    n : Entier
DEBUT
    s <- "42"
    n <- Valeur(s) + 1
    ECRIRE(n)
    ECRIRE(ConvCh(n))
    ECRIRE(ConvCh(3.14))
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "43\n43\n3.14\n");
}

#[test]
fn majuscule_minuscule() {
    let src = r#"
ALGORITHME T
DEBUT
    ECRIRE(Majuscule("bonjour"))
    ECRIRE(Minuscule("BONJOUR"))
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "BONJOUR\nbonjour\n");
}

#[test]
fn aleatoire_in_range() {
    let src = r#"
ALGORITHME T
VARIABLE
    x, i : Entier
DEBUT
    Pour i De 1 A 10 Faire
        x <- Aléatoire(100)
        Si x < 1 Ou x > 100 Alors
            ECRIRE("HORS BORNES")
        FinSi
    FinPour
    ECRIRE("ok")
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "ok\n");
}

#[test]
fn sous_chaine_out_of_bounds() {
    let src = r#"
ALGORITHME T
VARIABLE
    ch, out : Chaîne
DEBUT
    ch <- "abc"
    Sous_Chaîne(ch, out, 10)
FIN
"#;
    let (_, err, code) = run_bin(src, "");
    assert_eq!(code, 1);
    assert!(err.contains("hors bornes"), "stderr: {}", err);
}

#[test]
fn builtin_shadowing_is_rejected() {
    let src = r#"
Fonction Longueur(s : Chaîne) : Entier
Début
    Retourner 0
Fin

ALGORITHME T
DEBUT
    ECRIRE("x")
FIN
"#;
    let (_, err, code) = run_bin(src, "");
    assert_eq!(code, 1);
    assert!(
        err.contains("prédéfinie"),
        "stderr: {}", err
    );
}

#[test]
fn wrong_arg_type_is_rejected() {
    let src = r#"
ALGORITHME T
VARIABLE
    n : Entier
DEBUT
    ECRIRE(Longueur(n))
FIN
"#;
    let (_, err, code) = run_bin(src, "");
    assert_eq!(code, 1);
    assert!(
        err.contains("Chaîne") && err.contains("Entier"),
        "stderr: {}", err
    );
}

#[test]
fn procedure_as_function_is_rejected() {
    let src = r#"
ALGORITHME T
VARIABLE
    a : Chaîne
DEBUT
    a <- Concaténer("x", "y")
FIN
"#;
    let (_, err, code) = run_bin(src, "");
    assert_eq!(code, 1);
    assert!(
        err.contains("procédure") && err.contains("pas une fonction"),
        "stderr: {}", err
    );
}

#[test]
fn function_as_statement_is_rejected() {
    let src = r#"
ALGORITHME T
VARIABLE
    s : Chaîne
DEBUT
    s <- "x"
    Longueur(s)
FIN
"#;
    let (_, err, code) = run_bin(src, "");
    assert_eq!(code, 1);
    assert!(
        err.contains("fonction") && err.contains("pas une procédure"),
        "stderr: {}", err
    );
}

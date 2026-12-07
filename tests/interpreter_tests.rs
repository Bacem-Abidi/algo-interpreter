use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

/// Write `source` to a temp file, run the binary, feed `stdin_input`,
/// return (stdout, stderr, exit_code).
fn run_bin(source: &str, stdin_input: &str) -> (String, String, i32) {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("atsharp_test_{}.algo", nanos));
    fs::write(&path, source).expect("write temp file");

    let mut child = Command::new(env!("CARGO_BIN_EXE_atsharp"))
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn binary");

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(stdin_input.as_bytes())
        .expect("write stdin");
    // Close stdin so `Lire` at EOF gets a clean end.
    drop(child.stdin.take());

    let output = child.wait_with_output().expect("wait");
    fs::remove_file(&path).ok();

    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code().unwrap_or(-1),
    )
}

#[test]
fn hello_and_arithmetic() {
    let src = r#"
Algorithme Test
Variables
    x, y : Entier
    r : Réel
Début
    x <- 3
    y <- 4
    r <- 3 / 2
    Ecrire("x = ", x)
    Ecrire("y = ", y)
    Ecrire("r = ", r)
    Ecrire("somme = ", x + y)
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "x = 3\ny = 4\nr = 1.5\nsomme = 7\n");
}

#[test]
fn read_integer_and_real() {
    let src = r#"
Algorithme Moyenne
Variables
    a, b : Réel
    m : Réel
Début
    Ecrire("a ?")
    Lire(a)
    Ecrire("b ?")
    Lire(b)
    m <- (a + b) / 2
    Ecrire("m = ", m)
Fin
"#;
    let (out, err, code) = run_bin(src, "12.5\n7\n");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "a ?\nb ?\nm = 9.75\n");
}

#[test]
fn for_loop_pascal_semantics() {
    let src = r#"
Algorithme Somme
Variables
    i, n, total : Entier
Début
    n <- 5
    total <- 0
    Pour i De 1 A n Faire
        total <- total + i
    FinPour
    Ecrire(total)

    total <- 0
    Pour i De 5 A 1 Faire
        total <- total + i
    FinPour
    Ecrire(total)
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    // First = 15. Second = 0 (start > end → zero iterations).
    assert_eq!(out, "15\n0\n");
}

#[test]
fn while_and_repeat() {
    let src = r#"
Algorithme Boucles
Variables
    i : Entier
Début
    i <- 3
    TantQue i > 0 Faire
        Ecrire(i)
        i <- i - 1
    FinTantQue
    i <- 0
    Répéter
        i <- i + 2
    Jusqu'à i >= 6
    Ecrire(i)
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "3\n2\n1\n6\n");
}

#[test]
fn boolean_shortcircuit() {
    let src = r#"
Algorithme Logique
Variables
    a : Booléen
    x : Entier
Début
    a <- Faux
    x <- 0
    Si a Et (1 / x = 1) Alors
        Ecrire("inatteignable")
    Sinon
        Ecrire("court-circuité")
    FinSi
Fin
"#;
    // If short-circuit failed, `1 / x` (x = 0) would be a div-by-zero runtime error.
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "court-circuité\n");
}

#[test]
fn division_by_zero_is_a_runtime_error() {
    let src = r#"
Algorithme DivZero
Variables
    x : Entier
Début
    x <- 1 Div 0
    Ecrire(x)
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 1);
    assert!(out.is_empty());
    assert!(
        err.contains("division par zéro"),
        "unexpected stderr: {}",
        err
    );
}

#[test]
fn variable_named_a_does_not_conflict_with_loop_keyword() {
    let src = r#"
Algorithme ConflitA
Variables
    a, b : Entier
    m : Réel
    i : Entier
Début
    a <- 3
    b <- 5
    m <- (a + b) / 2
    Ecrire("moyenne = ", m)
    Pour i De a A b Faire
        Ecrire(i)
    FinPour
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    // m = 4.0 ; loop runs i = 3, 4, 5
    assert_eq!(out, "moyenne = 4.0\n3\n4\n5\n");
}

#[test]
fn array_1d_fill_and_sum() {
    let src = r#"
Algorithme Tab
Variables
    t : Tableau[1..5] de Entier
    i, s : Entier
Début
    Pour i De 1 A 5 Faire
        t[i] <- i * i
    FinPour
    s <- 0
    Pour i De 1 A 5 Faire
        s <- s + t[i]
    FinPour
    Ecrire(s)
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "55\n"); // 1+4+9+16+25
}

#[test]
fn array_2d_row_major() {
    let src = r#"
Algorithme Matrice
Variables
    m : Tableau[1..2, 1..3] de Entier
    i, j : Entier
Début
    Pour i De 1 A 2 Faire
        Pour j De 1 A 3 Faire
            m[i, j] <- i * 10 + j
        FinPour
    FinPour
    Ecrire(m[1, 1])
    Ecrire(m[1, 3])
    Ecrire(m[2, 2])
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "11\n13\n22\n");
}

#[test]
fn array_read_into_element() {
    let src = r#"
Algorithme LireTab
Variables
    t : Tableau[1..3] de Entier
    i : Entier
Début
    Pour i De 1 A 3 Faire
        Lire(t[i])
    FinPour
    Pour i De 1 A 3 Faire
        Ecrire(t[i])
    FinPour
Fin
"#;
    let (out, err, code) = run_bin(src, "7\n8\n9\n");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "7\n8\n9\n");
}

#[test]
fn array_out_of_bounds_is_a_runtime_error() {
    let src = r#"
Algorithme HorsBornes
Variables
    t : Tableau[1..5] de Entier
Début
    t[6] <- 10
Fin
"#;
    let (_, err, code) = run_bin(src, "");
    assert_eq!(code, 1);
    assert!(err.contains("hors bornes"), "unexpected stderr: {}", err);
}

#[test]
fn array_lower_bound_not_one() {
    let src = r#"
Algorithme ZeroBased
Variables
    t : Tableau[0..2] de Entier
    i : Entier
Début
    Pour i De 0 A 2 Faire
        t[i] <- i * 2
    FinPour
    Ecrire(t[0], t[1], t[2])
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "024\n"); // Ecrire concatenates without separator
}


#[test]
fn simple_function() {
    let src = r#"
Fonction Double(x : Entier) : Entier
Début
    Retourner x * x
Fin

Algorithme Test
Variables
    r : Entier
Début
    r <- Double(5)
    Ecrire(r)
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "25\n");
}

#[test]
fn recursive_factorial() {
    let src = r#"
Fonction Fact(n : Entier) : Entier
Début
    Si n <= 1 Alors
        Retourner 1
    FinSi
    Retourner n * Fact(n - 1)
Fin

Algorithme Test
Variables
    r : Entier
Début
    r <- Fact(6)
    Ecrire(r)
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "720\n");
}

#[test]
fn procedure_with_side_effect() {
    let src = r#"
Procédure Salut(nom : Chaîne)
Début
    Ecrire("Bonjour ", nom)
Fin

Algorithme Test
Début
    Salut("Bacem")
    Salut("AT#")
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "Bonjour Bacem\nBonjour AT#\n");
}

#[test]
fn array_param_passed_by_value() {
    let src = r#"
Fonction Somme(t : Tableau[1..3] de Entier) : Entier
Début
    Retourner t[1] + t[2] + t[3]
Fin

Procédure Modifier(t : Tableau[1..3] de Entier)
Début
    t[1] <- 999
Fin

Algorithme Test
Variables
    t : Tableau[1..3] de Entier
Début
    t[1] <- 1
    t[2] <- 2
    t[3] <- 3
    Ecrire(Somme(t))
    Modifier(t)
    Ecrire(t[1])
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    // Sum = 6; after Modifier, caller's t[1] is still 1 (pass-by-value)
    assert_eq!(out, "6\n1\n");
}

#[test]
fn function_params_shadow_globals() {
    let src = r#"
Fonction Doubler(x : Entier) : Entier
Début
    Retourner x * 2
Fin

Algorithme Test
Variables
    x : Entier
Début
    x <- 10
    Ecrire(Doubler(3))
    Ecrire(x)
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "6\n10\n");
}

#[test]
fn function_uses_global() {
    let src = r#"
Fonction GetG() : Entier
Début
    Retourner g
Fin

Algorithme Test
Variables
    g : Entier
Début
    g <- 42
    Ecrire(GetG())
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "42\n");
}

#[test]
fn bare_retourner_early_exits_procedure() {
    let src = r#"
Procédure Check(x : Entier)
Début
    Si x < 0 Alors
        Ecrire("négatif")
        Retourner
    FinSi
    Ecrire("positif")
Fin

Algorithme Test
Début
    Check(-5)
    Check(3)
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "négatif\npositif\n");
}

#[test]
fn no_algorithm_errors() {
    let src = r#"
Fonction Double(x : Entier) : Entier
Début
    Retourner x * x
Fin
"#;
    let (_, err, code) = run_bin(src, "");
    assert_eq!(code, 1);
    assert!(err.contains("aucun algorithme"), "stderr: {}", err);
}

#[test]
fn alias_array_and_scalar() {
    let src = r#"
Algorithme Test
Type
    Tab = Tableau[1..3] de Entier
    Nom = Chaîne
Variables
    t : Tab
    n : Nom
    i : Entier
Début
    n <- "Bacem"
    Pour i De 1 A 3 Faire
        t[i] <- i * 10
    FinPour
    Ecrire(n)
    Ecrire(t[1] + t[2] + t[3])
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "Bacem\n60\n");
}

#[test]
fn alias_visible_inside_function() {
    let src = r#"
Algorithme Test
Type
    Tab = Tableau[1..5] de Entier
Variables
    t : Tab
    i : Entier
Début
    Pour i De 1 A 5 Faire
        t[i] <- i
    FinPour
    Ecrire(Somme(t, 5))
Fin

Fonction Somme(arr : Tab; n : Entier) : Entier
Variables
    i, s : Entier
Début
    s <- 0
    Pour i De 1 A n Faire
        s <- s + arr[i]
    FinPour
    Retourner s
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "15\n");
}

#[test]
fn pdf_circonference_example() {
    let src = r#"
ALGORITHME Circonference_Cercle
CONSTANTE
    P : Réel = 3.14
VARIABLE
    R : Réel
    C : Réel
DEBUT
    ECRIRE("Saisir la valeur du rayon du cercle : ")
    LIRE(R)
    C <- 2 * R * P
    ECRIRE("La circonférence du cercle de rayon ", R, " = ", C)
FIN Circonference_Cercle
"#;
    let (out, err, code) = run_bin(src, "2.5\n");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(
        out,
        "Saisir la valeur du rayon du cercle : \nLa circonférence du cercle de rayon 2.5 = 15.7\n"
    );
}

#[test]
fn comment_line_and_block() {
    let src = r#"
// top level comment
ALGORITHME Test
/* block
   comment */
VARIABLE
    x : Entier    // trailing comment
DEBUT
    x <- 5
    { Pascal-style comment }
    ECRIRE(x)
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "5\n");
}

#[test]
fn decimal_comma_accepted() {
    let src = r#"
ALGORITHME Test
VARIABLE
    x : Réel
DEBUT
    x <- 3.14
    ECRIRE(x)
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "3.14\n");
}

#[test]
fn constant_used_in_expression() {
    let src = r#"
ALGORITHME Test
CONSTANTE
    Max : Entier = 100
VARIABLE
    x : Entier
DEBUT
    x <- Max * 2
    ECRIRE(x)
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "200\n");
}

#[test]
fn pdf_string_indexing_basic() {
    let src = r#"
ALGORITHME Test
VARIABLE
    ch : Chaîne
DEBUT
    ch <- "Bacem"
    ECRIRE(ch[1])
    ECRIRE(ch[3])
    ECRIRE(ch[5])
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "B\nc\nm\n");
}

#[test]
fn pdf_character_assignment() {
    let src = r#"
ALGORITHME Test
VARIABLE
    ch : Chaîne
DEBUT
    ch <- "ABCDE"
    ch[1] <- 'A'
    ch[4] <- 'D'
    ECRIRE(ch)
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "ABCDE\n");
}

#[test]
fn pdf_longueur_style_loop() {
    let src = r#"
ALGORITHME Test
VARIABLE
    ch : Chaîne
    i, n : Entier
DEBUT
    ch <- "RADAR"
    n <- 5
    Pour i De 1 A n Faire
        ECRIRE(ch[i])
    FinPour
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "R\nA\nD\nA\nR\n");
}

#[test]
fn string_index_out_of_bounds() {
    let src = r#"
ALGORITHME Test
VARIABLE
    ch : Chaîne
DEBUT
    ch <- "abc"
    ECRIRE(ch[5])
FIN
"#;
    let (_, err, code) = run_bin(src, "");
    assert_eq!(code, 1);
    assert!(err.contains("hors bornes"), "stderr: {}", err);
}

#[test]
fn string_multi_char_assignment_errors() {
    let src = r#"
ALGORITHME Test
VARIABLE
    ch : Chaîne
DEBUT
    ch <- "abc"
    ch[1] <- "XY"
FIN
"#;
    let (_, err, code) = run_bin(src, "");
    assert_eq!(code, 1);
    assert!(
        err.contains("longueur 1 attendue"),
        "stderr: {}",
        err
    );
}

#[test]
fn sinon_si_chain() {
    let src = r#"
ALGORITHME T
VARIABLE
    n : Entier
DEBUT
    n <- 15
    Si n >= 16 Alors
        ECRIRE("A")
    Sinon Si n >= 14 Alors
        ECRIRE("B")
    Sinon Si n >= 12 Alors
        ECRIRE("C")
    Sinon
        ECRIRE("D")
    FinSi
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "B\n");
}

#[test]
fn sinon_si_falls_to_final_sinon() {
    let src = r#"
ALGORITHME T
VARIABLE
    n : Entier
DEBUT
    n <- 5
    Si n >= 16 Alors
        ECRIRE("A")
    Sinon Si n >= 14 Alors
        ECRIRE("B")
    Sinon Si n >= 12 Alors
        ECRIRE("C")
    Sinon
        ECRIRE("D")
    FinSi
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "D\n");
}

#[test]
fn fixed_string_accepts_short_value() {
    let src = r#"
ALGORITHME T
VARIABLE
    ch : Chaîne[10]
DEBUT
    ch <- "abc"
    ECRIRE(ch)
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "abc\n");
}

#[test]
fn fixed_string_compile_time_literal_check() {
    let src = r#"
ALGORITHME T
VARIABLE
    ch : Chaîne[3]
DEBUT
    ch <- "abcdef"
FIN
"#;
    let (_, err, code) = run_bin(src, "");
    assert_eq!(code, 1);
    assert!(
        err.contains("chaîne trop longue") && err.contains("capacité 3"),
        "stderr: {}", err
    );
}

#[test]
fn fixed_string_runtime_check_via_expression() {
    let src = r#"
ALGORITHME T
VARIABLE
    ch, long : Chaîne[3]
    src : Chaîne
DEBUT
    src <- "abcdef"
    ch <- src
FIN
"#;
    let (_, err, code) = run_bin(src, "");
    assert_eq!(code, 1);
    assert!(
        err.contains("chaîne trop longue"),
        "stderr: {}", err
    );
}

#[test]
fn fixed_string_read_checks_length() {
    let src = r#"
ALGORITHME T
VARIABLE
    ch : Chaîne[3]
DEBUT
    LIRE(ch)
FIN
"#;
    let (_, err, code) = run_bin(src, "abcdef\n");
    assert_eq!(code, 1);
    assert!(
        err.contains("saisie trop longue"),
        "stderr: {}", err
    );
}

#[test]
fn fixed_string_indexing_works() {
    let src = r#"
ALGORITHME T
VARIABLE
    ch : Chaîne[10]
DEBUT
    ch <- "RADAR"
    ECRIRE(ch[1])
    ECRIRE(ch[5])
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "R\nR\n");
}

#[test]
fn selon_simple_match() {
    let src = r#"
ALGORITHME T
VARIABLE
    x : Entier
DEBUT
    x <- 2
    Selon x Faire
        Cas 1 :
            ECRIRE("un")
        Cas 2 :
            ECRIRE("deux")
        Cas 3 :
            ECRIRE("trois")
    FinSelon
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "deux\n");
}

#[test]
fn selon_multi_value_case() {
    let src = r#"
ALGORITHME T
VARIABLE
    x : Entier
DEBUT
    x <- 3
    Selon x Faire
        Cas 1, 2 :
            ECRIRE("petit")
        Cas 3, 4, 5 :
            ECRIRE("moyen")
        Sinon
            ECRIRE("grand")
    FinSelon
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "moyen\n");
}

#[test]
fn selon_sinon_fallback() {
    let src = r#"
ALGORITHME T
VARIABLE
    x : Entier
DEBUT
    x <- 99
    Selon x Faire
        Cas 1 :
            ECRIRE("un")
        Sinon
            ECRIRE("autre")
    FinSelon
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "autre\n");
}

#[test]
fn selon_no_match_no_sinon() {
    let src = r#"
ALGORITHME T
VARIABLE
    x : Entier
DEBUT
    x <- 99
    Selon x Faire
        Cas 1 :
            ECRIRE("un")
        Cas 2 :
            ECRIRE("deux")
    FinSelon
    ECRIRE("après")
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "après\n");
}

#[test]
fn selon_strings() {
    let src = r#"
ALGORITHME T
VARIABLE
    jour : Chaîne
DEBUT
    jour <- "samedi"
    Selon jour Faire
        Cas "lundi", "mardi", "mercredi", "jeudi", "vendredi" :
            ECRIRE("semaine")
        Cas "samedi", "dimanche" :
            ECRIRE("week-end")
        Sinon
            ECRIRE("jour inconnu")
    FinSelon
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "week-end\n");
}

#[test]
fn selon_booleans() {
    let src = r#"
ALGORITHME T
VARIABLE
    ok : Booléen
DEBUT
    ok <- Vrai
    Selon ok Faire
        Cas Vrai :
            ECRIRE("oui")
        Cas Faux :
            ECRIRE("non")
    FinSelon
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "oui\n");
}

#[test]
fn selon_returns_from_function() {
    let src = r#"
Fonction Nombre(n : Entier) : Chaîne
Début
    Selon n Faire
        Cas 1 :
            Retourner "un"
        Cas 2 :
            Retourner "deux"
    FinSelon
    Retourner "autre"
Fin

ALGORITHME T
VARIABLE
    r : Chaîne
DEBUT
    r <- Nombre(2)
    ECRIRE(r)
    r <- Nombre(42)
    ECRIRE(r)
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "deux\nautre\n");
}

#[test]
fn selon_negative_case_value() {
    let src = r#"
ALGORITHME T
VARIABLE
    x : Entier
DEBUT
    x <- -1
    Selon x Faire
        Cas -1 :
            ECRIRE("moins un")
        Cas 1 :
            ECRIRE("un")
        Sinon
            ECRIRE("autre")
    FinSelon
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "moins un\n");
}

#[test]
fn selon_inline_case_body() {
    let src = r#"
ALGORITHME T
VARIABLE
    x : Entier
DEBUT
    x <- 2
    Selon x Faire
        Cas 1: ECRIRE("un")
        Cas 2: ECRIRE("deux")
        Cas 3: ECRIRE("trois")
    FinSelon
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "deux\n");
}


#[test]
fn inline_record_basic() {
    let src = r#"
ALGORITHME T
VARIABLE
    p : ENREGISTREMENT
        Nom : Chaîne
        Age : Entier
    FIN ENREGISTREMENT
DEBUT
    p.Nom <- "Bacem"
    p.Age <- 20
    ECRIRE(p.Nom)
    ECRIRE(p.Age)
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "Bacem\n20\n");
}

#[test]
fn named_record_via_type() {
    let src = r#"
ALGORITHME T
TYPE
    Personne = ENREGISTREMENT
        Nom : Chaîne
        Age : Entier
    FIN ENREGISTREMENT
VARIABLE
    p : Personne
DEBUT
    p.Nom <- "Ali"
    p.Age <- 22
    ECRIRE(p.Nom, " a ", p.Age, " ans")
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "Ali a 22 ans\n");
}

#[test]
fn array_of_records() {
    let src = r#"
ALGORITHME T
TYPE
    Etudiant = ENREGISTREMENT
        Nom : Chaîne
        Note : Entier
    FIN ENREGISTREMENT
VARIABLE
    C : Tableau[1..3] de Etudiant
    i : Entier
DEBUT
    C[1].Nom <- "A"
    C[1].Note <- 15
    C[2].Nom <- "B"
    C[2].Note <- 18
    C[3].Nom <- "C"
    C[3].Note <- 12
    Pour i De 1 A 3 Faire
        ECRIRE(C[i].Nom, " : ", C[i].Note)
    FinPour
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "A : 15\nB : 18\nC : 12\n");
}

#[test]
fn record_default_values() {
    let src = r#"
ALGORITHME T
VARIABLE
    p : ENREGISTREMENT
        N : Entier
        R : Réel
        S : Chaîne
        B : Booléen
    FIN ENREGISTREMENT
DEBUT
    ECRIRE(p.N)
    ECRIRE(p.R)
    ECRIRE("[" , p.S, "]")
    Si p.B Alors
        ECRIRE("vrai")
    Sinon
        ECRIRE("faux")
    FinSi
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "0\n0.0\n[]\nfaux\n");
}

#[test]
fn record_field_in_condition() {
    let src = r#"
ALGORITHME T
VARIABLE
    p : ENREGISTREMENT
        Age : Entier
    FIN ENREGISTREMENT
DEBUT
    p.Age <- 25
    Si p.Age >= 18 Alors
        ECRIRE("Majeur")
    Sinon
        ECRIRE("Mineur")
    FinSi
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "Majeur\n");
}

#[test]
fn record_whole_array_via_alias() {
    let src = r#"
ALGORITHME T
TYPE
    Etudiant = ENREGISTREMENT
        Nom : Chaîne
        Note : Entier
    FIN ENREGISTREMENT
    Groupe = Tableau[1..3] de Etudiant
VARIABLE
    G : Groupe
DEBUT
    G[1].Nom <- "X"
    G[1].Note <- 10
    ECRIRE(G[1].Nom, " ", G[1].Note)
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "X 10\n");
}

#[test]
fn var_scalar_modifies_caller() {
    let src = r#"
Procédure Double(VAR x : Entier)
Début
    x <- x * 2
Fin

ALGORITHME T
VARIABLE
    n : Entier
DEBUT
    n <- 5
    Double(n)
    ECRIRE(n)
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "10\n");
}

#[test]
fn var_array_modifies_caller() {
    let src = r#"
Procédure Remplir(VAR t : Tableau[1..3] de Entier)
Variables
    i : Entier
Début
    Pour i De 1 A 3 Faire
        t[i] <- i * 10
    FinPour
Fin

ALGORITHME T
VARIABLE
    t : Tableau[1..3] de Entier
    i : Entier
DEBUT
    Remplir(t)
    Pour i De 1 A 3 Faire
        ECRIRE(t[i])
    FinPour
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "10\n20\n30\n");
}

#[test]
fn var_element_of_array() {
    let src = r#"
Procédure Double(VAR x : Entier)
Début
    x <- x * 2
Fin

ALGORITHME T
VARIABLE
    t : Tableau[1..3] de Entier
DEBUT
    t[1] <- 5
    t[2] <- 10
    t[3] <- 15
    Double(t[2])
    ECRIRE(t[1], " ", t[2], " ", t[3])
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "5 20 15\n");
}

#[test]
fn var_field_of_record() {
    let src = r#"
Procédure Anniversaire(VAR age : Entier)
Début
    age <- age + 1
Fin

ALGORITHME T
VARIABLE
    p : ENREGISTREMENT
        Nom : Chaîne
        Age : Entier
    FIN ENREGISTREMENT
DEBUT
    p.Nom <- "Ali"
    p.Age <- 20
    Anniversaire(p.Age)
    ECRIRE(p.Nom, " ", p.Age)
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "Ali 21\n");
}

#[test]
fn var_and_value_mixed() {
    let src = r#"
Procédure Echange(VAR a : Entier; VAR b : Entier)
Variables
    tmp : Entier
Début
    tmp <- a
    a <- b
    b <- tmp
Fin

ALGORITHME T
VARIABLE
    x, y : Entier
DEBUT
    x <- 1
    y <- 2
    Echange(x, y)
    ECRIRE(x, " ", y)
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "2 1\n");
}

#[test]
fn var_record_whole_replacement() {
    let src = r#"


Procédure Reset(VAR p : Point)
Début
    p.X <- 0
    p.Y <- 0
Fin

ALGORITHME T
TYPE
    Point = ENREGISTREMENT
        X : Entier
        Y : Entier
    FIN ENREGISTREMENT
VARIABLE
    pt : Point
DEBUT
    pt.X <- 5
    pt.Y <- 10
    Reset(pt)
    ECRIRE(pt.X, ",", pt.Y)
FIN
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "0,0\n");
}

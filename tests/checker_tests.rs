// Re-export the modules we need. In a real project, this file would `use atsharp::*`
// — for that, we'd need a lib.rs. For now, we test via the binary's public API by
// adding a small lib target. See Cargo.toml change below.

use atsharp::checker::Checker;
use atsharp::lexer::Lexer;
use atsharp::parser::Parser;

fn check_source(src: &str) -> Vec<String> {
    let tokens = Lexer::new(src).tokenize().expect("lexing failed");
    let program = Parser::new(tokens).parse().expect("parsing failed");
    Checker::new().check(&program).iter().map(|e| e.message.clone()).collect()
}

#[test]
fn valid_program_has_no_errors() {
    let src = r#"
Algorithme Ok
Variables
    n : Entier
Début
    n <- 1
    n <- n + 1
Fin
"#;
    assert!(check_source(src).is_empty());
}

#[test]
fn undeclared_variable_is_reported() {
    let src = r#"
Algorithme Bad
Variables
    n : Entier
Début
    n <- m + 1
Fin
"#;
    let errs = check_source(src);
    assert!(errs.iter().any(|m| m.contains("`m` non déclarée")));
}

#[test]
fn real_to_integer_assignment_is_rejected() {
    let src = r#"
Algorithme Bad
Variables
    n : Entier
    r : Réel
Début
    n <- r
Fin
"#;
    let errs = check_source(src);
    assert!(errs.iter().any(|m| m.contains("type `Réel`")));
}

#[test]
fn integer_to_real_assignment_is_ok() {
    let src = r#"
Algorithme Ok
Variables
    n : Entier
    r : Réel
Début
    r <- n
Fin
"#;
    assert!(check_source(src).is_empty());
}

#[test]
fn duplicate_declaration_is_reported() {
    let src = r#"
Algorithme Bad
Variables
    x : Entier
    x : Réel
Début
    x <- 1
Fin
"#;
    let errs = check_source(src);
    assert!(errs.iter().any(|m| m.contains("déjà déclarée")));
}

#[test]
fn non_boolean_condition_is_rejected() {
    let src = r#"
Algorithme Bad
Variables
    n : Entier
Début
    Si n Alors
        n <- 0
    FinSi
Fin
"#;
    let errs = check_source(src);
    assert!(errs.iter().any(|m| m.contains("type `Booléen`")));
}

#[test]
fn real_for_bound_is_rejected() {
    let src = r#"
Algorithme Bad
Variables
    i : Entier
    a : Réel
Début
    Pour i De 1 A a Faire
        i <- i
    FinPour
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("borne de fin") && m.contains("`Entier`")),
        "expected a bound-type error, got: {:?}",
        errs
    );
}

#[test]
fn real_start_bound_is_rejected() {
    let src = r#"
Algorithme Bad
Variables
    i : Entier
Début
    Pour i De 1.5 A 3 Faire
        i <- i
    FinPour
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("borne de début") && m.contains("`Entier`")),
        "expected a bound-type error, got: {:?}",
        errs
    );
}

#[test]
fn whole_array_assignment_is_rejected() {
    let src = r#"
Algorithme Bad
Variables
    a, b : Tableau[1..3] de Entier
Début
    a <- b
Fin
"#;
    let errs = check_source(src);
    assert!(errs.iter().any(|m| m.contains("tableau") && m.contains("copiez")));
}

#[test]
fn array_used_as_scalar_is_rejected() {
    let src = r#"
Algorithme Bad
Variables
    t : Tableau[1..3] de Entier
Début
    Ecrire(t)
Fin
"#;
    let errs = check_source(src);
    assert!(errs.iter().any(|m| m.contains("valeur scalaire")));
}

#[test]
fn wrong_index_count_is_rejected() {
    let src = r#"
Algorithme Bad
Variables
    m : Tableau[1..2, 1..3] de Entier
Début
    Ecrire(m[1])
Fin
"#;
    let errs = check_source(src);
    assert!(errs.iter().any(|m| m.contains("attend 2 indices")));
}

#[test]
fn indexing_scalar_is_rejected() {
    let src = r#"
Algorithme Bad
Variables
    x : Entier
Début
    Ecrire(x[1])
Fin
"#;
    let errs = check_source(src);
    assert!(errs.iter().any(|m| m.contains("scalaire") && m.contains("indexée")));
}

#[test]
fn real_index_is_rejected() {
    let src = r#"
Algorithme Bad
Variables
    t : Tableau[1..3] de Entier
    r : Réel
Début
    Ecrire(t[r])
Fin
"#;
    let errs = check_source(src);
    assert!(errs.iter().any(|m| m.contains("indice") && m.contains("`Entier`")));
}


#[test]
fn procedure_used_in_expression_is_rejected() {
    let src = r#"
Procédure P(x : Entier)
Début
    Ecrire(x)
Fin

Algorithme Bad
Variables
    n : Entier
Début
    n <- P(5)
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("procédure") && m.contains("expression")),
        "got: {:?}", errs
    );
}

#[test]
fn function_used_as_statement_is_rejected() {
    let src = r#"
Fonction F(x : Entier) : Entier
Début
    Retourner x
Fin

Algorithme Bad
Début
    F(5)
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("fonction") && m.contains("procédure")),
        "got: {:?}", errs
    );
}

#[test]
fn wrong_arg_count_is_rejected() {
    let src = r#"
Fonction Double(x : Entier) : Entier
Début
    Retourner x * x
Fin

Algorithme Bad
Variables
    r : Entier
Début
    r <- Double(1, 2)
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("attend 1 argument") && m.contains("2 fournis")),
        "got: {:?}", errs
    );
}

#[test]
fn return_type_mismatch_is_rejected() {
    let src = r#"
Fonction F() : Entier
Début
    Retourner "hello"
Fin

Algorithme Main
Début
    Ecrire(F())
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("type de retour") && m.contains("Entier")),
        "got: {:?}", errs
    );
}

#[test]
fn retourner_value_in_procedure_is_rejected() {
    let src = r#"
Procédure P()
Début
    Retourner 5
Fin

Algorithme Main
Début
    P()
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("procédure") && m.contains("ne retourne pas")),
        "got: {:?}", errs
    );
}

#[test]
fn duplicate_function_name_is_rejected() {
    let src = r#"
Fonction F() : Entier
Début
    Retourner 1
Fin

Fonction F() : Entier
Début
    Retourner 2
Fin

Algorithme Main
Début
    Ecrire(F())
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("déjà déclarée")),
        "got: {:?}", errs
    );
}

#[test]
fn local_var_conflicting_with_param_is_rejected() {
    let src = r#"
Fonction F(x : Entier) : Entier
Variables
    x : Entier
Début
    x <- 5
    Retourner x
Fin

Algorithme Main
Début
    Ecrire(F(1))
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("conflit avec un paramètre")),
        "got: {:?}", errs
    );
}

#[test]
fn simple_alias_is_accepted() {
    let src = r#"
Algorithme Test
Type
    Tab = Tableau[1..10] de Entier
Variables
    t : Tab
Début
    t[1] <- 5
Fin
"#;
    assert!(check_source(src).is_empty());
}

#[test]
fn scalar_alias_is_accepted() {
    let src = r#"
Algorithme Test
Type
    Nom = Chaîne
Variables
    n : Nom
Début
    n <- "hello"
Fin
"#;
    assert!(check_source(src).is_empty());
}

#[test]
fn alias_to_alias_is_accepted() {
    let src = r#"
Algorithme Test
Type
    Base = Tableau[1..5] de Entier
    Alias = Base
Variables
    t : Alias
Début
    t[1] <- 1
Fin
"#;
    assert!(check_source(src).is_empty());
}

#[test]
fn undefined_alias_is_rejected() {
    let src = r#"
Algorithme Test
Variables
    t : Tab
Début
    t[1] <- 1
Fin
"#;
    let errs = check_source(src);
    assert!(errs.iter().any(|m| m.contains("type `Tab` non déclaré")));
}

#[test]
fn duplicate_alias_is_rejected() {
    let src = r#"
Algorithme Test
Type
    T = Entier
    T = Réel
Variables
    x : T
Début
    x <- 1
Fin
"#;
    let errs = check_source(src);
    assert!(errs.iter().any(|m| m.contains("déjà déclaré")));
}

#[test]
fn alias_used_in_function_signature() {
    let src = r#"
Algorithme Test
Type
    Tab = Tableau[1..10] de Entier
Début
    Ecrire(F(t))
Fin

Fonction F(t : Tab) : Entier
Début
    Retourner t[1]
Fin
"#;
    // Note: variable t is undeclared in Test — but the point is the Tab alias
    // resolves correctly in F's signature. So F's body has no type error.
    let errs = check_source(src);
    // We expect an error about `t` undeclared, but NOT about `Tab`
    assert!(!errs.iter().any(|m| m.contains("type `Tab`")));
}

#[test]
fn nested_array_alias_is_rejected() {
    let src = r#"
Algorithme Test
Type
    Inner = Tableau[1..3] de Entier
    Outer = Tableau[1..2] de Inner
Variables
    x : Outer
Début
    x[1] <- Inner
Fin
"#;
    let errs = check_source(src);
    assert!(errs.iter().any(|m| m.contains("tableaux imbriqués")));
}

#[test]
fn assignment_to_constant_is_rejected() {
    let src = r#"
ALGORITHME Test
CONSTANTE
    P : Réel = 3.14
VARIABLE
    x : Réel
DEBUT
    P <- 5
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("constante") && m.contains("modifiée")),
        "got: {:?}", errs
    );
}

#[test]
fn lire_into_constant_is_rejected() {
    let src = r#"
ALGORITHME Test
CONSTANTE
    P : Réel = 3.14
DEBUT
    LIRE(P)
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("constante") && m.contains("utilisez une variable")),
        "got: {:?}", errs
    );
}

#[test]
fn incompatible_constant_value_is_rejected() {
    let src = r#"
ALGORITHME Test
CONSTANTE
    P : Entier = 3.14
DEBUT
    ECRIRE(P)
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("incompatible") && m.contains("Entier")),
        "got: {:?}", errs
    );
}

#[test]
fn string_indexing_returns_chaine() {
    let src = r#"
ALGORITHME Test
VARIABLE
    ch, c : Chaîne
DEBUT
    ch <- "hello"
    c <- ch[1]
Fin
"#;
    assert!(check_source(src).is_empty());
}

#[test]
fn string_index_with_real_is_rejected() {
    let src = r#"
ALGORITHME Test
VARIABLE
    ch : Chaîne
    r : Réel
DEBUT
    Ecrire(ch[r])
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("indice de chaîne") && m.contains("Entier")),
        "got: {:?}", errs
    );
}

#[test]
fn fixed_string_as_for_var_is_rejected() {
    let src = r#"
ALGORITHME T
VARIABLE
    ch : Chaîne[5]
DEBUT
    Pour ch De 1 A 5 Faire
        Ecrire(ch)
    FinPour
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("variable de boucle") && m.contains("Chaîne")),
        "got: {:?}", errs
    );
}

#[test]
fn fixed_string_alias_is_accepted() {
    let src = r#"
ALGORITHME T
Type
    CIN = Chaîne[8]
VARIABLE
    c : CIN
DEBUT
    c <- "12345678"
Fin
"#;
    assert!(check_source(src).is_empty());
}

#[test]
fn selon_type_mismatch_is_rejected() {
    let src = r#"
ALGORITHME T
VARIABLE
    ch : Chaîne
DEBUT
    Selon ch Faire
        Cas 1 :
            Ecrire("un")
    FinSelon
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("incompatible") && m.contains("SELON")),
        "got: {:?}", errs
    );
}

#[test]
fn selon_duplicate_value_is_rejected() {
    let src = r#"
ALGORITHME T
VARIABLE
    x : Entier
DEBUT
    Selon x Faire
        Cas 1 :
            Ecrire("a")
        Cas 2, 1 :
            Ecrire("b")
    FinSelon
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("dupliquée") && m.contains("SELON")),
        "got: {:?}", errs
    );
}

#[test]
fn selon_on_array_is_rejected() {
    let src = r#"
ALGORITHME T
VARIABLE
    t : Tableau[1..3] de Entier
DEBUT
    Selon t Faire
        Cas 1 :
            Ecrire("un")
    FinSelon
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("tableau") && m.contains("scalaire")),
        "got: {:?}", errs
    );
}


#[test]
fn unknown_field_is_rejected() {
    let src = r#"
ALGORITHME T
VARIABLE
    p : ENREGISTREMENT
        Nom : Chaîne
    FIN ENREGISTREMENT
DEBUT
    Ecrire(p.Age)
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("champ `Age` introuvable")),
        "got: {:?}", errs
    );
}

#[test]
fn field_on_scalar_is_rejected() {
    let src = r#"
ALGORITHME T
VARIABLE
    x : Entier
DEBUT
    Ecrire(x.field)
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("enregistrement") && m.contains("champ")),
        "got: {:?}", errs
    );
}

#[test]
fn record_as_scalar_is_rejected() {
    let src = r#"
ALGORITHME T
VARIABLE
    p : ENREGISTREMENT
        Nom : Chaîne
    FIN ENREGISTREMENT
DEBUT
    Ecrire(p)
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("enregistrement") && m.contains("scalaire")),
        "got: {:?}", errs
    );
}

#[test]
fn nested_record_is_rejected() {
    let src = r#"
ALGORITHME T
TYPE
    Inner = ENREGISTREMENT
        X : Entier
    FIN ENREGISTREMENT
    Outer = ENREGISTREMENT
        I : Inner
    FIN ENREGISTREMENT
VARIABLE
    o : Outer
DEBUT
    Ecrire(1)
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("imbriqués")),
        "got: {:?}", errs
    );
}

#[test]
fn var_arg_literal_is_rejected() {
    let src = r#"
Procédure P(VAR x : Entier)
Début
    x <- 0
Fin

ALGORITHME T
DEBUT
    P(5)
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("VAR") && m.contains("variable")),
        "got: {:?}", errs
    );
}

#[test]
fn var_arg_expression_is_rejected() {
    let src = r#"
Procédure P(VAR x : Entier)
Début
    x <- 0
Fin

ALGORITHME T
VARIABLE
    a, b : Entier
DEBUT
    P(a + b)
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("VAR")),
        "got: {:?}", errs
    );
}

#[test]
fn var_arg_call_result_is_rejected() {
    let src = r#"
Fonction F() : Entier
Début
    Retourner 1
Fin

Procédure P(VAR x : Entier)
Début
    x <- 0
Fin

ALGORITHME T
DEBUT
    P(F())
Fin
"#;
    let errs = check_source(src);
    assert!(
        errs.iter().any(|m| m.contains("VAR")),
        "got: {:?}", errs
    );
}

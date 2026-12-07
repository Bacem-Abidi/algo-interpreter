<p align="center">
  <img src="assets/logo.png" alt="AT# logo" width="280">
</p>

# AT# — Interpréteur pour l'algorithmique tunisienne

**AT#** est un interpréteur natif pour le pseudo-code algorithmique enseigné en Tunisie
(programme officiel du lycée et de la première année universitaire). Il lit les fichiers
`.algo` et les exécute **exactement comme dans les cours** — mêmes mots-clés, même
syntaxe, mêmes conventions.

Écrit en **Rust** pour être rapide (démarrage < 5 ms), léger (~1 Mo binaire) et portable
(Linux, macOS, Windows) sans dépendance runtime.

```
$ atsharp hello.algo
Quel est ton nom ?
Bacem
Bonjour Bacem
```

---

## Sommaire

- [Pourquoi AT# ?](#pourquoi-at)
- [Installation](#installation)
- [Utilisation](#utilisation)
- [Référence du langage](#référence-du-langage)
  - [Structure d'un programme](#structure-dun-programme)
  - [Constantes](#constantes)
  - [Types définis](#types-définis)
  - [Variables](#variables)
  - [Instructions](#instructions)
  - [Opérateurs](#opérateurs)
  - [Structures de contrôle](#structures-de-contrôle)
  - [Tableaux](#tableaux)
  - [Chaînes de caractères](#chaînes-de-caractères)
  - [Fonctions et procédures](#fonctions-et-procédures)
  - [Commentaires](#commentaires)
- [Exemples complets](#exemples-complets)
- [État du projet](#état-du-projet)
- [Développement](#développement)
- [License](#license)

---

## Pourquoi AT# ?

Les étudiants tunisiens apprennent l'algorithmique dans un pseudo-code précis, défini
par le programme officiel. Les outils existants (Python, C, Scratch…) imposent une
syntaxe différente et ajoutent une couche d'apprentissage parasite.

**AT# s'efforce d'accepter le code exact des cahiers et des sujets de bac**, sans
traduction. Quelques exemples :

| Le cours écrit…                         | AT# accepte                             |
| --------------------------------------- | --------------------------------------- |
| `Début` ou `DEBUT` ou `debut`           | ✅ insensible à la casse et aux accents |
| `AFFECTATION ← 5` ou `AFFECTATION <- 5` | ✅ les deux flèches                     |
| `VARIABLE` ou `VARIABLES`               | ✅ singulier et pluriel                 |
| `3.14` ou `3,14`                        | ✅ point ou virgule décimale            |
| `'A'` ou `"A"`                          | ✅ apostrophes et guillemets            |
| `// …` ou `/* … */` ou `{ … }`          | ✅ trois styles de commentaires         |
| `FIN NomAlgorithme`                     | ✅ le nom après `FIN` est optionnel     |

---

## Installation

### Linux et macOS — une ligne (recommandé aujourd'hui)

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/YOUR-USERNAME/atsharp/releases/latest/download/atsharp-installer.sh | sh
```

### Windows — PowerShell

```powershell
powershell -c "irm https://github.com/YOUR-USERNAME/atsharp/releases/latest/download/atsharp-installer.ps1 | iex"
```

### Depuis les sources

Prérequis : **Rust 1.70+** ([rustup.rs](https://rustup.rs)).

```bash
git clone https://github.com/Bacem-Abidi/algo-interpreter.git
cd algo-interpreter
cargo install --path .
```

La commande `atsharp` est alors disponible dans votre `PATH`.

### Vérifier l'installation

```bash
atsharp --version
```

### Alternative — sans installation

```bash
cargo run --release -- chemin/vers/fichier.algo
```

---

## Utilisation

```
atsharp <fichier.algo> [options]
```

| Option     | Effet                                        |
| ---------- | -------------------------------------------- |
| _(aucune)_ | Analyse + vérification + exécution           |
| `--lex`    | Affiche les tokens (debug du lexer)          |
| `--ast`    | Affiche l'arbre syntaxique (debug du parser) |
| `--check`  | Vérifie seulement, sans exécuter             |

Exemples :

```bash
# Exécution normale
atsharp examples/circonference.algo

# Vérification syntaxique seule (utile en CI)
atsharp --check mon_exercice.algo

# Redirection d'entrée (utile pour les tests)
printf "2.5\n" | atsharp examples/circonference.algo
```

### Codes de sortie

| Code | Signification                                          |
| ---- | ------------------------------------------------------ |
| `0`  | Succès                                                 |
| `1`  | Erreur lexicale, syntaxique, sémantique ou d'exécution |

Les erreurs sont imprimées avec **ariadne** pour plus details:

```
✗ 1 erreur sémantique détectée

[S001] Error: variable `y` non déclarée
   ╭─[ /tmp/bad.algo:5:5 ]
   │
 5 │     y <- 5
   │     ┬
   │     ╰── variable `y` non déclarée
   │
   │ Note: à la ligne 5, colonne 5
───╯
```

Toutes les erreurs sont signalées en une seule passe — comme un vrai compilateur.

---

## Référence du langage

### Structure d'un programme

Un fichier `.algo` peut contenir :

1. Zéro ou plusieurs **fonctions** et **procédures** (top-level)
2. Exactement un **algorithme** principal (point d'entrée)

L'ordre n'importe pas : les fonctions peuvent être avant ou après l'algorithme.

```algo
Fonction Carre(x : Entier) : Entier
Début
    Retourner x * x
Fin

Algorithme Principal
Variables
    r : Entier
Début
    r <- Carre(5)
    Ecrire(r)
Fin
```

Un algorithme ou une fonction est structuré ainsi :

```
ALGORITHME nom
CONSTANTE
    /* constantes */
TYPE
    /* types définis */
VARIABLE
    /* variables */
FONCTION / PROCÉDURE
    /* sous-programmes (uniquement au niveau racine) */
DÉBUT
    /* corps */
FIN nom   /* le nom final est optionnel */
```

Les sections `CONSTANTE`, `TYPE` et `VARIABLE` sont **facultatives** et peuvent
être omises si elles sont vides.

### Constantes

Déclarées entre `Constante` et `Variable`, avec une valeur littérale obligatoire.

```algo
CONSTANTE
    Pi : Réel = 3.14
    MAX : Entier = 100
    Salutation : Chaîne = "Bonjour"
    Actif : Booléen = Vrai
```

Une constante **ne peut pas** être modifiée. Toute tentative d'affectation est
rejetée par le vérificateur avec un message explicite.

### Types définis

Section optionnelle pour nommer des types, notamment les tableaux.

```algo
TYPE
    Tab = Tableau[1..20] de Entier
    Nom = Chaîne
    Matrice = Tableau[1..3, 1..3] de Réel

VARIABLE
    t : Tab
    eleve : Nom
    m : Matrice
```

Règles :

- Les alias sont **visibles dans tout le fichier** (portée fichier)
- L'alias doit être déclaré **avant** son utilisation
- Alias vers alias autorisé : `Alias = Tab` fonctionne si `Tab` est défini avant
- Tableaux imbriqués (`Tableau[…] de Tableau[…]`) **refusés** — utilisez `Tableau[1..n, 1..m]`

### Variables

```algo
VARIABLE
    i, n : Entier
    moyenne : Réel
    nom : Chaîne
    trouve : Booléen
    notes : Tableau[1..20] de Entier
```

Types de base :

| Type      | Exemple                | Notes                |
| --------- | ---------------------- | -------------------- |
| `Entier`  | `42`, `-7`             | entier signé 64 bits |
| `Réel`    | `3.14`, `3,14`, `-0.5` | flottant 64 bits     |
| `Chaîne`  | `"Bonjour"`, `'A'`     | UTF-8                |
| `Booléen` | `Vrai`, `Faux`         | —                    |

Les variables sont **initialisées à zéro** à la déclaration :
`0`, `0.0`, `""`, `Faux`, tableau rempli de la valeur par défaut.

### Instructions

**Affectation :**

```algo
x <- 5
x ← 5              /* même chose */
nom <- "Bacem"
notes[3] <- 15
ch[1] <- 'A'
```

**Lecture / écriture :**

```algo
Ecrire("Bonjour ", nom)
Ecrire("Résultat : ", x, " et ", y)
Lire(x)
Lire(nom)
Lire(notes[i])
Lire(ch[i])
```

`Ecrire` concatène ses arguments **sans séparateur**, puis ajoute un saut de ligne.
`Lire` lit **une ligne** par variable, convertie selon le type déclaré.

### Opérateurs

| Catégorie        | Opérateurs                 |
| ---------------- | -------------------------- |
| Arithmétique     | `+` `-` `*` `/`            |
| Division entière | `Div`, `Mod`               |
| Comparaison      | `=` `<>` `<` `>` `<=` `>=` |
| Logique          | `Et`, `Ou`, `Non`          |

Règles de typage :

- `Entier + Entier → Entier`
- `Entier + Réel` ou `Réel + Réel → Réel` (élargissement implicite)
- `Chaîne + Chaîne → Chaîne` (concaténation)
- `/` renvoie **toujours** un `Réel` (division réelle)
- `Div`, `Mod` sur `Entier` uniquement
- `Et` / `Ou` sont **court-circuités** (utile pour `i <= n Et t[i] > 0`)
- `=` pour l'égalité, `<>` pour l'inégalité (Pascal-style)

### Structures de contrôle

**Si / Sinon :**

```algo
Si x >= 10 Alors
    Ecrire("Admis")
Sinon
    Ecrire("Refusé")
FinSi
```

**TantQue :**

```algo
TantQue i <= n Faire
    Ecrire(i)
    i <- i + 1
FinTantQue
```

**Pour (Pascal — compteur entier) :**

```algo
Pour i De 1 A n Faire
    total <- total + i
FinPour
```

Les bornes sont évaluées **une seule fois**, avant la boucle. Si `début > fin`, la
boucle ne s'exécute **pas du tout** (comportement Pascal classique).

**Répéter … Jusqu'à :**

```algo
Répéter
    Ecrire("Continuer ? (o/n)")
    Lire(reponse)
Jusqu'à reponse = "n"
```

Le corps s'exécute **au moins une fois**, puis la condition de sortie est vérifiée
après chaque itération.

### Tableaux

Syntaxe de déclaration :

```algo
VARIABLE
    t     : Tableau[1..10] de Entier
    m     : Tableau[1..3, 1..3] de Réel
    zero  : Tableau[0..9] de Entier      /* bornes personnalisées */
```

- Les **bornes doivent être des littéraux entiers** (`1..10`, pas `1..n`).
- Les **indices** peuvent être des expressions (`t[i * 2 + 1]`).
- Les **bornes** sont vérifiées à l'exécution — un dépassement produit une
  erreur claire, pas un crash.

Accès et affectation :

```algo
t[1] <- 42
Ecrire(t[1])
Ecrire(m[i, j])
```

Règles :

- Pas d'affectation globale (`t1 <- t2` refusé) — copier élément par élément
- Un tableau ne peut pas être utilisé comme valeur scalaire (`Ecrire(t)` refusé)
- Un tableau passé à une fonction est **copié** (passage par valeur)
- Les tableaux sont indexés avec les bornes **déclarées** (`Tableau[1..10]`
  s'indexe de 1 à 10, `Tableau[0..9]` de 0 à 9)

### Chaînes de caractères

Une chaîne est indexable caractère par caractère, **base 1** (convention du
programme tunisien).

```algo
VARIABLE
    ch : Chaîne
DEBUT
    ch <- "Bonjour"
    Ecrire(ch[1])          /* B */
    Ecrire(ch[4])          /* j */
    ch[1] <- 'H'
    Ecrire(ch)             /* Honjour */
FIN
```

Règles :

- Indices **commencent à 1** (comme dans le PDF officiel)
- `ch[i]` renvoie une chaîne de **longueur 1**
- `ch[i] <- 'A'` exige une chaîne de longueur exactement 1
- Bornes vérifiées à l'exécution (`ch[10]` sur `"abc"` → erreur claire)

Les fonctions `Longueur`, `Trouve`, `Concaténer`, `Sous_Chaîne` sont en cours
d'implémentation (Phase 9, voir [roadmap](#état-du-projet)).

### Fonctions et procédures

**Fonction** — retourne une valeur :

```algo
Fonction Carre(x : Entier) : Entier
Début
    Retourner x * x
Fin
```

**Procédure** — sans valeur de retour :

```algo
Procédure Afficher(x : Entier)
Début
    Ecrire("Valeur = ", x)
Fin
```

Appels :

```algo
r <- Carre(5)         /* dans une expression, uniquement pour les Fonctions */
Afficher(42)          /* en instruction, uniquement pour les Procédures */
```

Règles sémantiques :

| Règle                                | Comportement                                                                            |
| ------------------------------------ | --------------------------------------------------------------------------------------- |
| **Passage par valeur**               | Scalaires et tableaux copiés à l'appel                                                  |
| **Variables globales**               | Visibles dans le corps des fonctions                                                    |
| **Paramètres masquent les globales** | `Fonction F(x : Entier)` avec global `x` — `x` est le paramètre                         |
| **Variables locales**                | Déclarées après `Variables`, portée limitée à la fonction                               |
| **`Retourner`**                      | Dans une `Fonction` : valeur obligatoire. Dans une `Procédure` : optionnel (early-exit) |
| **Récursion**                        | Autorisée, profondeur max 10 000 appels                                                 |
| **Sous-programmes imbriqués**        | Pas supportés — les `Fonction`/`Procédure` sont au niveau racine                        |

**Fonction récursive (Factorielle) :**

```algo
Fonction Fact(n : Entier) : Entier
Début
    Si n <= 1 Alors
        Retourner 1
    FinSi
    Retourner n * Fact(n - 1)
Fin
```

**Procédure avec early-exit :**

```algo
Procédure Verifier(x : Entier)
Début
    Si x < 0 Alors
        Ecrire("négatif")
        Retourner
    FinSi
    Ecrire("positif")
Fin
```

**Passage d'un tableau :**

```algo
Fonction Somme(t : Tableau[1..10] de Entier; n : Entier) : Entier
Variables
    i, s : Entier
Début
    s <- 0
    Pour i De 1 A n Faire
        s <- s + t[i]
    FinPour
    Retourner s
Fin
```

Les bornes du tableau dans le paramètre doivent correspondre à celles de
l'argument (vérifié statiquement).

### Commentaires

Trois styles, tous acceptés :

```algo
// Commentaire de ligne

/* Commentaire
   multi-lignes */

{ Commentaire Pascal-style }
```

Utilisables n'importe où : entre les déclarations, dans le corps, après une
instruction, etc.

---

## Exemples complets

Voir le dossier [`examples/`](examples/) :

| Fichier              | Démontre                                                         |
| -------------------- | ---------------------------------------------------------------- |
| `hello.algo`         | Saisie + affichage conditionnel                                  |
| `boucle.algo`        | Boucle `Pour` avec somme                                         |
| `moyenne.algo`       | Opérations réelles, `Si`/`Sinon`                                 |
| `notes.algo`         | Tableaux, recherche de maximum                                   |
| `types.algo`         | Alias de types (`Type`), tableaux en paramètres                  |
| `fonctions.algo`     | Fonctions récursives, procédures, tableaux                       |
| `circonference.algo` | **L'exemple canonique du cours** — constantes, I/O, arithmétique |

**Exemple court — la circonférence (Chapitre 1 du cours officiel) :**

```algo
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
```

```
$ printf "2.5\n" | atsharp examples/circonference.algo
Saisir la valeur du rayon du cercle :
La circonférence du cercle de rayon 2.5 = 15.7
```

---

## État du projet

### ✅ Fonctionnel aujourd'hui (Phases 1–8)

- [x] Lexer complet (accents, casse, `←`/`<-`, `..`, virgule décimale, commentaires)
- [x] Parser récursif descendant, mots-clés doux (`a` variable vs. `A` boucle)
- [x] Vérificateur sémantique multi-portées (signale **toutes** les erreurs, triées)
- [x] Interpréteur avec pile d'appels, récursion, court-circuit logique
- [x] Types scalaires : `Entier`, `Réel`, `Chaîne`, `Booléen`
- [x] Tableaux 1D et 2D, bornes personnalisées, vérification runtime
- [x] Chaînes indexables (base 1) — lecture et écriture caractère par caractère
- [x] `Si` / `Sinon` / `FinSi`
- [x] `TantQue`, `Pour`, `Répéter … Jusqu'à`
- [x] `Fonction` / `Procédure`, récursion, paramètres, variables locales
- [x] Section `Constante`
- [x] Section `Type` (alias, y compris alias de tableaux)
- [x] 63 tests automatisés, zéro warning
- [x] **Fonctions prédéfinies numériques** : `Abs`, `Racine`, `Arrondi`, `Ent`,
      `Puissance`, `Aléatoire`
- [x] **Fonctions prédéfinies texte** : `Longueur`, `Trouve`, `Majuscule`,
      `Minuscule`, `Valeur`, `ConvCh`
- [x] **Procédures prédéfinies texte** : `Concaténer`, `Sous_Chaîne`
- [x] **Chaînes à taille fixe** : `Ch : Chaîne[8]`
- [x] `SELON … CAS … FinSelon` (switch)
- [x] REPL interactif (`atsharp` sans argument)
- [x] Messages d'erreur avec soulignement visuel (via `ariadne`)
- [x] `SINON SI` chaîné

### 📋 Prévu

- [ ] Sous-programmes déclarés dans l'en-tête de l'algorithme (au lieu de top-level)
- [ ] Packaging : `cargo-dist`, Homebrew, AUR, winget

---

## Développement

### Prérequis

- Rust 1.70+ (édition 2021)
- Aucune dépendance C ou système

### Compilation

```bash
cargo build              # debug
cargo build --release    # optimisé (~1 Mo binaire)
```

### Tests

```bash
cargo test                          # tous les tests
cargo test --test checker_tests     # seulement le vérificateur
cargo test --test interpreter_tests # seulement l'interpréteur
```

### Structure du code

```
src/
├── main.rs           # CLI
├── lib.rs            # réexport public
├── token.rs          # TokenKind + Token
├── lexer.rs          # Analyse lexicale (commentaires, nombres, chaînes)
├── ast.rs            # Arbres (Program, Stmt, Expr, VarType…)
├── parser.rs         # Analyse syntaxique récursive descendante
├── error.rs          # LexError, ParseError
├── checker.rs        # Vérification sémantique multi-portées
├── value.rs          # Valeurs runtime (Int, Real, Str, Bool, Array)
└── interpreter.rs    # Évaluation (pile d'appels, environnement)
└── diagnostics.rs    # Ariadne erreur format
```

### Ajouter un test

```rust
// dans tests/interpreter_tests.rs
#[test]
fn mon_nouveau_test() {
    let src = r#"
Algorithme Test
Début
    Ecrire(1 + 1)
Fin
"#;
    let (out, err, code) = run_bin(src, "");
    assert_eq!(code, 0, "stderr: {}", err);
    assert_eq!(out, "2\n");
}
```

### Contribuer une fonction prédéfinie

Les builtins vivent dans un module `builtins.rs` (Phase 9). Le pipeline est :

1. Ajouter la signature dans le tableau `builtins::SIGNATURES`
2. Implémenter la logique dans `builtins::call`
3. Brancher le dispatch dans `checker::check_expr` (`Expr::Call`) et
   `interpreter::eval_expr` (`Expr::Call`) **avant** la recherche des fonctions
   utilisateur
4. Ajouter un test dans `tests/interpreter_tests.rs`

---

## License

MIT — voir `LICENSE`. Libre d'utilisation pédagogique, commerciale et dérivée.

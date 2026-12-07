use std::collections::HashMap;

use crate::ast::*;
use crate::builtins::{self, ArgKind, BuiltinSig, RetType};

#[derive(Debug, Clone)]
pub struct SemanticError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

impl std::fmt::Display for SemanticError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ligne {}, colonne {} : {}",
            self.line, self.column, self.message
        )
    }
}

#[derive(Clone)]
struct FunctionSig {
    params: Vec<(String, VarType, bool)>, 
    return_type: Option<Type>,
    line: usize,
    column: usize,
}

struct CurrentFunction {
    name: String,
    return_type: Option<Type>,
}

#[derive(Debug, Clone)]
struct FrameEntry {
    ty: VarType,
    is_constant: bool,
}

pub struct Checker {
    errors: Vec<SemanticError>,
    functions: HashMap<String, FunctionSig>,
    type_aliases: HashMap<String, VarType>,
    globals: HashMap<String, FrameEntry>, 
    globals_pos: HashMap<String, (usize, usize)>,
    locals: HashMap<String, FrameEntry>,
    current_function: Option<CurrentFunction>,
}

impl Checker {
    pub fn new() -> Self {
        Self {
            errors: Vec::new(),
            functions: HashMap::new(),
            type_aliases: HashMap::new(),
            globals: HashMap::new(),
            globals_pos: HashMap::new(),
            locals: HashMap::new(),
            current_function: None,
        }
    }

    /// Run all checks and return the list of errors, sorted by source position.
    pub fn check(mut self, program: &Program) -> Vec<SemanticError> {
        // 1. Collect all Type aliases (file-scoped) — in source order
        let mut all_aliases: Vec<&TypeAlias> = Vec::new();
        if let Some(algo) = &program.algorithm {
            all_aliases.extend(&algo.types);
        }
        for f in &program.functions {
            all_aliases.extend(&f.types);
        }
        for alias in all_aliases {
            if self.type_aliases.contains_key(&alias.name) {
                self.error(
                    format!("type `{}` déjà déclaré", alias.name),
                    alias.line,
                    alias.column,
                );
                continue;
            }
            let resolved = self.resolve_var_type_ref(&alias.ty, alias.line, alias.column);
            if let Some(vt) = resolved {
                self.type_aliases.insert(alias.name.clone(), vt);
            }
        }

        if let Some(algo) = &program.algorithm {
            self.register_global_constants(&algo.constants);
        }

        // 2. Register function signatures
        for f in &program.functions {
            if builtins::lookup(&f.name).is_some() {
                self.error(
                    format!(
                        "`{}` est une fonction/procédure prédéfinie, choisissez un autre nom",
                        f.name
                    ),
                    f.line,
                    f.column,
                );
                continue;
            }
            if let Some(existing) = self.functions.get(&f.name) {
                self.error(
                    format!(
                        "fonction/procédure `{}` déjà déclarée (première déclaration à la ligne {}, colonne {})",
                        f.name, existing.line, existing.column
                    ),
                    f.line,
                    f.column,
                );
                continue;
            }
            let mut params = Vec::new();
            for p in &f.params {
                match self.resolve_var_type_ref(&p.ty, p.line, p.column) {
                    Some(vt) => params.push((p.name.clone(), vt, p.is_var)),
                    None => {} // error already recorded
                }
            }
            let return_type = match &f.return_type {
                Some(TypeRef::Builtin(t)) => Some(*t),
                Some(TypeRef::Named(n)) => match self.type_aliases.get(n).cloned() {
                    Some(VarType::Scalar(t)) => Some(t),
                    Some(VarType::Array { .. }) => {
                        self.error(
                            format!("le type de retour `{}` ne peut pas être un tableau", n),
                            f.line,
                            f.column,
                        );
                        None
                    }
                    Some(VarType::FixedString(_)) => Some(Type::Chaine),
                    Some(VarType::Record(_)) => {
                        self.error(
                            format!("le type de retour `{}` ne peut pas être un enregistrement", n),
                            f.line,
                            f.column,
                        );
                        None
                    }
                    None => {
                        self.error(format!("type `{}` non déclaré", n), f.line, f.column);
                        None
                    }
                },
                None => None,
            };
            self.functions.insert(
                f.name.clone(),
                FunctionSig {
                    params,
                    return_type,
                    line: f.line,
                    column: f.column,
                },
            );
        }

    // 3. Register global variables
    if let Some(algo) = &program.algorithm {
        self.register_globals(&algo.variables);
    }

    // 4. Check algorithm body
    if let Some(algo) = &program.algorithm {
        for stmt in &algo.body {
            self.check_stmt(stmt);
        }
    }

    // 5. Check function bodies
    for f in &program.functions {
        self.check_function(f);
    }

    self.errors.sort_by_key(|e| (e.line, e.column));
    self.errors
}

    // ----- Declarations -----

    fn register_globals(&mut self, decls: &[VarDecl]) {
        for decl in decls {
            let resolved = match self.resolve_var_type_ref(&decl.ty, decl.line, decl.column) {
                Some(vt) => vt,
                None => continue, // error already recorded
            };
            for name in &decl.names {
                if let Some((pl, pc)) = self.globals_pos.get(name) {
                    self.error(
                        format!(
                            "variable `{}` déjà déclarée (première déclaration à la ligne {}, colonne {})",
                            name, pl, pc
                        ),
                        decl.line,
                        decl.column,
                    );
                } else {
                    if self.globals.contains_key(name) {
                        let (pl, pc) = self.globals_pos.get(name).copied().unwrap_or((decl.line, decl.column));
                        self.error(
                            format!(
                                "`{}` est déjà déclaré (première déclaration à la ligne {}, colonne {})",
                                name, pl, pc
                            ),
                            decl.line,
                            decl.column,
                        );
                    } else {
                        self.globals.insert(name.clone(), FrameEntry { ty: resolved.clone(), is_constant: false });
                        self.globals_pos.insert(name.clone(), (decl.line, decl.column));
                    }
                }
            }
        }
    }

    fn register_locals(&mut self, decls: &[VarDecl]) {
        for decl in decls {
            let resolved = match self.resolve_var_type_ref(&decl.ty, decl.line, decl.column) {
                Some(vt) => vt,
                None => continue,
            };
            for name in &decl.names {
                if self.locals.contains_key(name) {
                    self.error(
                        format!(
                            "variable locale `{}` déjà déclarée (conflit avec un paramètre ou une autre variable locale)",
                            name
                        ),
                        decl.line,
                        decl.column,
                    );
                } else {
                    self.locals.insert(
                        name.clone(),
                        FrameEntry {
                            ty: resolved.clone(),
                            is_constant: false,
                        },
                    );
                }
            }
        }
    }

    // fn check_array_bounds(&mut self, decl: &VarDecl) {
    //     if let VarType::Array { bounds, .. } = &decl.ty {
    //         let mut total: i128 = 1;
    //         for (lo, hi) in bounds {
    //             if lo > hi {
    //                 self.error(
    //                     format!(
    //                         "bornes invalides dans le tableau : {} .. {} (borne inférieure > borne supérieure)",
    //                         lo, hi
    //                     ),
    //                     decl.line,
    //                     decl.column,
    //                 );
    //                 total = 0;
    //             } else {
    //                 total = total.saturating_mul((hi - lo + 1) as i128);
    //             }
    //         }
    //         if total > 10_000_000 {
    //             self.error(
    //                 format!("tableau trop grand : {} éléments (limite 10 000 000)", total),
    //                 decl.line,
    //                 decl.column,
    //             );
    //         }
    //     }
    // }

    fn check_function(&mut self, f: &Function) {
        self.locals.clear();

        let mut param_pos: HashMap<String, (usize, usize)> = HashMap::new();
        for p in &f.params {
            if let Some((pl, pc)) = param_pos.get(&p.name) {
                self.error(
                    format!(
                        "paramètre `{}` dupliqué (première déclaration à la ligne {}, colonne {})",
                        p.name, pl, pc
                    ),
                    p.line,
                    p.column,
                );
            } else {
                param_pos.insert(p.name.clone(), (p.line, p.column));
                if let Some(vt) = self.resolve_var_type_ref(&p.ty, p.line, p.column) {
                    self.locals.insert(
                        p.name.clone(),
                        FrameEntry {
                            ty: vt,
                            is_constant: false,
                        },
                    );
                }
            }
        }

        self.register_local_constants(&f.constants);
        self.register_locals(&f.variables);

        self.current_function = Some(CurrentFunction {
            name: f.name.clone(),
            return_type: match &f.return_type {
                Some(TypeRef::Builtin(t)) => Some(*t),
                Some(TypeRef::Named(n)) => match self.type_aliases.get(n).cloned() {
                    Some(VarType::Scalar(t)) => Some(t),
                    _ => None,
                },
                None => None,
            },
        });
        for stmt in &f.body {
            self.check_stmt(stmt);
        }
        self.current_function = None;
        self.locals.clear();
    }

    fn lookup(&self, name: &str) -> Option<VarType> {
        self.locals
            .get(name)
            .map(|e| e.ty.clone())
            .or_else(|| self.globals.get(name).map(|e| e.ty.clone()))
    }

    fn is_constant_name(&self, name: &str) -> bool {
        self.locals
            .get(name)
            .map(|e| e.is_constant)
            .or_else(|| self.globals.get(name).map(|e| e.is_constant))
            .unwrap_or(false)
    }

    // ----- Statements -----

    fn check_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Assign {
                target,
                value,
                line,
                column,
            } => {
                let value_ty = self.check_expr(value);
                match target {
                    AssignTarget::Var(name) => {
                        if self.is_constant_name(name) {
                            self.error(
                                format!(
                                    "`{}` est une constante ; elle ne peut pas être modifiée",
                                    name
                                ),
                                *line,
                                *column,
                            );
                            // Still check RHS for other errors
                            return;
                        }
                        match self.lookup(name) {
                            None => self.error(
                                format!("variable `{}` non déclarée", name),
                                *line,
                                *column,
                            ),
                            Some(VarType::Array { .. }) => self.error(
                                format!(
                                    "affectation impossible : `{}` est un tableau ; copiez élément par élément avec `{}[...] <- ...`",
                                    name, name
                                ),
                                *line,
                                *column,
                            ),
                            Some(VarType::Record(_)) => {
                                self.error(
                                    format!(
                                        "l'enregistrement `{}` ne peut pas être utilisé comme valeur scalaire ; accédez à un champ avec `{}.…`",
                                        name, name
                                    ),
                                    *line,
                                    *column,
                                );
                            }
                            Some(VarType::FixedString(n)) => {
                                // Type check as Chaîne
                                if let Some(vty) = value_ty {
                                    if !is_assignable(vty, Type::Chaine) {
                                        self.error(
                                            format!(
                                                "impossible d'affecter une valeur de type `{}` à la variable `{}` de type `Chaîne[{}]`",
                                                vty.name(), name, n
                                            ),
                                            *line,
                                            *column,
                                        );
                                    }
                                }
                                // Compile-time capacity check for string literals
                                if let Expr::Str(s) = value {
                                    let len = s.chars().count();
                                    if len > n {
                                        self.error(
                                            format!(
                                                "chaîne trop longue pour `{}` : {} caractères, capacité {}",
                                                name, len, n
                                            ),
                                            *line,
                                            *column,
                                        );
                                    }
                                }
                            }

                            Some(VarType::Scalar(ty)) => {
                                if let Some(vty) = value_ty {
                                    if !is_assignable(vty, ty) {
                                        self.error(
                                            format!(
                                                "impossible d'affecter une valeur de type `{}` à la variable `{}` de type `{}`",
                                                vty.name(), name, ty.name()
                                            ),
                                            *line,
                                            *column,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    AssignTarget::Field { base, field } => {
                        // Base must be Ident or Index; resolve to a VarType::Record
                        let base_ty = match self.resolve_expr_var_type(base) {
                            Some(vt) => vt,
                            None => return,
                        };
                        match base_ty {
                            VarType::Record(rt) => match rt.fields.iter().find(|(n, _)| n == field) {
                                Some((_, field_ty)) => {
                                    if let Some(vty) = value_ty {
                                        let ok = match field_ty {
                                            VarType::Scalar(ft) => is_assignable(vty, *ft),
                                            VarType::FixedString(_) => is_assignable(vty, Type::Chaine),
                                            _ => false,
                                        };
                                        if !ok {
                                            self.error(
                                                format!(
                                                    "impossible d'affecter une valeur de type `{}` au champ `{}`",
                                                    vty.name(), field
                                                ),
                                                *line, *column,
                                            );
                                        }
                                    }
                                }
                                None => self.error(
                                    format!("champ `{}` introuvable dans l'enregistrement", field),
                                    *line, *column,
                                ),
                            },
                            _ => self.error(
                                format!("accès au champ `{}` sur une valeur non-enregistrement", field),
                                *line, *column,
                            ),
                        }
                    }
                    AssignTarget::Index { name, indices } => {
                        let elem_ty = self.check_index_target(name, indices, *line, *column);
                        if let (Some(vty), Some(ety)) = (value_ty, elem_ty) {
                            if !is_assignable(vty, ety) {
                                self.error(
                                    format!(
                                        "impossible d'affecter une valeur de type `{}` à un élément de `{}` de type `{}`",
                                        vty.name(), name, ety.name()
                                    ),
                                    *line,
                                    *column,
                                );
                            }
                        }
                    }
                }
            }

            Stmt::Selon {
                expr,
                cases,
                otherwise,
                line,
                column,
            } => {
                let expr_ty = self.check_expr(expr);

                // Duplicate detection across all cases
                let mut seen: Vec<(&CaseValue, usize, usize)> = Vec::new();

                for branch in cases {
                    for v in &branch.values {
                        let vt = case_value_type(v);
                        if let Some(et) = expr_ty {
                            if !compatible_for_equality(et, vt) {
                                self.error(
                                    format!(
                                        "valeur de CAS de type `{}` incompatible avec `SELON` de type `{}`",
                                        vt.name(),
                                        et.name()
                                    ),
                                    branch.line,
                                    branch.column,
                                );
                            }
                        }
                        if let Some((_, pl, pc)) =
                            seen.iter().find(|(existing, _, _)| case_values_equal(existing, v))
                        {
                            self.error(
                                format!(
                                    "valeur dupliquée dans SELON (déjà vue à la ligne {}, colonne {})",
                                    pl, pc
                                ),
                                branch.line,
                                branch.column,
                            );
                        } else {
                            seen.push((v, branch.line, branch.column));
                        }
                    }
                    for s in &branch.body {
                        self.check_stmt(s);
                    }
                }

                if let Some(other) = otherwise {
                    for s in other {
                        self.check_stmt(s);
                    }
                }

                let _ = (line, column); // used implicitly via branch positions
            }

            Stmt::If {
                condition,
                then_block,
                else_block,
                line,
                column,
            } => {
                self.check_bool_condition(condition, "Si", *line, *column);
                for s in then_block {
                    self.check_stmt(s);
                }
                if let Some(eb) = else_block {
                    for s in eb {
                        self.check_stmt(s);
                    }
                }
            }

            Stmt::While {
                condition,
                body,
                line,
                column,
            } => {
                self.check_bool_condition(condition, "TantQue", *line, *column);
                for s in body {
                    self.check_stmt(s);
                }
            }

            Stmt::Repeat {
                body,
                condition,
                line,
                column,
            } => {
                for s in body {
                    self.check_stmt(s);
                }
                self.check_bool_condition(condition, "Jusqu'à", *line, *column);
            }

            Stmt::For {
                var,
                start,
                end,
                body,
                line,
                column,
            } => {
                if self.is_constant_name(var) {
                    self.error(
                        format!(
                            "la variable de boucle `{}` ne peut pas être une constante",
                            var
                        ),
                        *line,
                        *column,
                    );
                }
                match self.lookup(var) {
                    None => self.error(
                        format!("variable `{}` non déclarée", var),
                        *line,
                        *column,
                    ),
                    Some(VarType::Scalar(Type::Entier)) => {}
                    Some(VarType::Scalar(other)) => self.error(
                        format!(
                            "la variable de boucle `{}` doit être de type `Entier`, trouvée `{}`",
                            var,
                            other.name()
                        ),
                        *line,
                        *column,
                    ),
                    Some(VarType::Array { .. }) => self.error(
                        format!("la variable de boucle `{}` ne peut pas être un tableau", var),
                        *line,
                        *column,
                    ),
                    Some(VarType::Record(_)) => self.error(
                        format!(
                            "la variable de boucle `{}` ne peut pas être un enregistrement",
                            var
                        ),
                        *line,
                        *column,
                    ),
                    Some(VarType::FixedString(_)) => self.error(
                        format!(
                            "la variable de boucle `{}` doit être de type `Entier`, trouvée `Chaîne`",
                            var
                        ),
                        *line,
                        *column,
                    ),
                }
                if let Some(t) = self.check_expr(start) {
                    if t != Type::Entier {
                        self.error(
                            format!(
                                "la borne de début d'une boucle `Pour` doit être de type `Entier`, trouvée `{}`",
                                t.name()
                            ),
                            *line,
                            *column,
                        );
                    }
                }
                if let Some(t) = self.check_expr(end) {
                    if t != Type::Entier {
                        self.error(
                            format!(
                                "la borne de fin d'une boucle `Pour` doit être de type `Entier`, trouvée `{}`",
                                t.name()
                            ),
                            *line,
                            *column,
                        );
                    }
                }
                for s in body {
                    self.check_stmt(s);
                }
            }

            Stmt::Write { args, .. } => {
                for a in args {
                    self.check_expr(a);
                }
            }

            Stmt::Read {
                targets,
                line,
                column,
            } => {
                for t in targets {
                    match t {
                        AssignTarget::Var(name) => {
                            if self.is_constant_name(name) {
                                self.error(
                                    format!("`{}` est une constante ; utilisez une variable", name),
                                    *line,
                                    *column,
                                );
                                continue;
                            }

                            match self.lookup(name) {

                                None => self.error(
                                    format!("variable `{}` non déclarée", name),
                                    *line,
                                    *column,
                                ),
                                Some(VarType::Array { .. }) => self.error(
                                    format!(
                                        "`Lire` ne peut pas lire un tableau entier ; utilisez `Lire({}[i])`",
                                        name
                                    ),
                                    *line,
                                    *column,
                                ),
                                Some(VarType::FixedString(_)) => {}
                                Some(VarType::Scalar(_)) => {}
                                Some(VarType::Record(_)) => self.error(
                                    format!(
                                        "`Lire` ne peut pas lire un enregistrement entier ; utilisez `Lire({}.champ)`",
                                        name
                                    ),
                                    *line,
                                    *column,
                                ),
                            }
                        }
                        AssignTarget::Index { name, indices } => {
                            self.check_index_target(name, indices, *line, *column);
                        }
                        AssignTarget::Field { base, field } => {
                            if let Some(vt) = self.resolve_expr_var_type(base) {
                                match vt {
                                    VarType::Record(rt) => {
                                        if rt.fields.iter().all(|(n, _)| n != field) {
                                            self.error(
                                                format!("champ `{}` introuvable", field),
                                                *line, *column,
                                            );
                                        }
                                    }
                                    _ => self.error(
                                        format!("accès au champ `{}` sur une valeur non-enregistrement", field),
                                        *line, *column,
                                    ),
                                }
                            }
                        }
                    }
                }
            }

            Stmt::Return { value, line, column } => {
                match &self.current_function {
                    None => self.error(
                        "`Retourner` n'est autorisé que dans une fonction ou une procédure"
                            .to_string(),
                        *line,
                        *column,
                    ),
                    Some(func) => match (func.return_type, value.as_ref()) {
                        (Some(ret_ty), Some(expr)) => {
                            if let Some(t) = self.check_expr(expr) {
                                if !is_assignable(t, ret_ty) {
                                    self.error(
                                        format!(
                                            "type de retour : `{}` attendu, trouvé `{}`",
                                            ret_ty.name(),
                                            t.name()
                                        ),
                                        *line,
                                        *column,
                                    );
                                }
                            }
                        }
                        (Some(ret_ty), None) => self.error(
                            format!(
                                "la fonction `{}` doit retourner une valeur de type `{}`",
                                func.name,
                                ret_ty.name()
                            ),
                            *line,
                            *column,
                        ),
                        (None, Some(expr)) => {
                            self.error(
                                format!(
                                    "la procédure `{}` ne retourne pas de valeur",
                                    func.name
                                ),
                                *line,
                                *column,
                            );
                            self.check_expr(expr);
                        }
                        (None, None) => {} // early return from procedure — OK
                    },
                }
            }
            Stmt::CallStmt { name, args, line, column } => {
                // Builtin?
                if let Some(sig) = builtins::lookup(name) {
                    if sig.ret != RetType::None {
                        self.error(
                            format!(
                                "`{}` est une fonction prédéfinie, pas une procédure ; utilisez son résultat dans une expression",
                                name
                            ),
                            *line,
                            *column,
                        );
                    }
                    self.check_builtin_call(name,&sig, args, *line, *column);
                    return;
                }

                // User procedure (unchanged logic)
                match self.functions.get(name).cloned() {
                    None => {
                        if self.lookup(name).is_some() {
                            self.error(
                                format!("`{}` est une variable, pas une procédure", name),
                                *line,
                                *column,
                            );
                        } else {
                            self.error(
                                format!("procédure `{}` non déclarée", name),
                                *line,
                                *column,
                            );
                        }
                    }
                    Some(sig) => {
                        if sig.return_type.is_some() {
                            self.error(
                                format!(
                                    "`{}` est une fonction, pas une procédure",
                                    name
                                ),
                                *line,
                                *column,
                            );
                        }
                        self.check_call_args(name, &sig, args, *line, *column);
                    }
                }
            }
        }
    }

    fn check_bool_condition(&mut self, cond: &Expr, ctx: &str, line: usize, column: usize) {
        if let Some(t) = self.check_expr(cond) {
            if t != Type::Booleen {
                self.error(
                    format!(
                        "la condition de `{}` doit être de type `Booléen`, trouvée `{}`",
                        ctx,
                        t.name()
                    ),
                    line,
                    column,
                );
            }
        }
    }

    // ----- Expressions -----

    /// Returns `Some(type)` on success; `None` if the expression has an error
    /// (which has already been recorded). Callers that need a type should
    /// skip further checks on `None` to avoid cascading errors.
    fn check_expr(&mut self, expr: &Expr) -> Option<Type> {
        match expr {
            Expr::Integer(_) => Some(Type::Entier),
            Expr::Real(_) => Some(Type::Reel),
            Expr::Str(_) => Some(Type::Chaine),
            Expr::Bool(_) => Some(Type::Booleen),

            Expr::Ident { name, line, column } => match self.lookup(name) {
                Some(VarType::FixedString(_)) => Some(Type::Chaine),
                Some(VarType::Scalar(t)) => Some(t),
                Some(VarType::Array { .. }) => {
                    self.error(
                        format!(
                            "le tableau `{}` ne peut pas être utilisé comme une valeur scalaire ; utilisez `{}[...]`",
                            name, name
                        ),
                        *line,
                        *column,
                    );
                    None
                }
                Some(VarType::Record(_)) => {
                    self.error(
                        format!(
                            "l'enregistrement `{}` ne peut pas être utilisé comme valeur scalaire ; accédez à un champ avec `{}.…`",
                            name, name
                        ),
                        *line,
                        *column,
                    );
                    None
                }
                None => {
                    self.error(format!("variable `{}` non déclarée", name), *line, *column);
                    None
                }
            },
            Expr::Field { base, field, line, column } => {
                let base_ty = self.resolve_expr_var_type(base)?;
                match base_ty {
                    VarType::Record(rt) => match rt.fields.iter().find(|(n, _)| n == field) {
                        Some((_, VarType::Scalar(t))) => Some(*t),
                        Some((_, VarType::FixedString(_))) => Some(Type::Chaine),
                        Some((_, _)) => {
                            self.error(
                                format!("le champ `{}` est de type complexe ; accès scalaire impossible", field),
                                *line, *column,
                            );
                            None
                        }
                        None => {
                            self.error(
                                format!("champ `{}` introuvable dans l'enregistrement", field),
                                *line, *column,
                            );
                            None
                        }
                    },
                    _ => {
                        self.error(
                            format!("accès au champ `{}` sur une valeur qui n'est pas un enregistrement", field),
                            *line, *column,
                        );
                        None
                    }
                }
            }

            Expr::Index {
                name,
                indices,
                line,
                column,
            } => self.check_index_target(name, indices, *line, *column),

            Expr::Call { name, args, line, column } => {
                // Builtin?
                if let Some(sig) = builtins::lookup(name) {
                    if sig.ret == RetType::None {
                        self.error(
                            format!(
                                "`{}` est une procédure prédéfinie, pas une fonction",
                                name
                            ),
                            *line,
                            *column,
                        );
                        self.check_builtin_call(name,&sig, args, *line, *column);
                        return None;
                    }
                    return self.check_builtin_call(name,&sig, args, *line, *column);
                }

                // User function (unchanged logic)
                let sig = match self.functions.get(name).cloned() {
                    Some(s) => s,
                    None => {
                        if self.lookup(name).is_some() {
                            self.error(
                                format!("`{}` est une variable, pas une fonction", name),
                                *line,
                                *column,
                            );
                        } else {
                            self.error(
                                format!("fonction `{}` non déclarée", name),
                                *line,
                                *column,
                            );
                        }
                        return None;
                    }
                };
                if sig.return_type.is_none() {
                    self.error(
                        format!(
                            "`{}` est une procédure, pas une fonction ; elle ne peut pas être utilisée dans une expression",
                            name
                        ),
                        *line,
                        *column,
                    );
                }
                self.check_call_args(name, &sig, args, *line, *column);
                sig.return_type
            }
            Expr::Unary {
                op,
                operand,
                line,
                column,
            } => {
                let t = self.check_expr(operand)?;
                match op {
                    UnOp::Neg if is_numeric(t) => Some(t),
                    UnOp::Neg => {
                        self.error(
                            format!(
                                "l'opérateur `-` nécessite un opérande numérique, trouvé `{}`",
                                t.name()
                            ),
                            *line,
                            *column,
                        );
                        None
                    }
                    UnOp::Not if t == Type::Booleen => Some(Type::Booleen),
                    UnOp::Not => {
                        self.error(
                            format!(
                                "l'opérateur `Non` nécessite un opérande `Booléen`, trouvé `{}`",
                                t.name()
                            ),
                            *line,
                            *column,
                        );
                        None
                    }
                }
            }

            Expr::Binary {
                op,
                left,
                right,
                line,
                column,
            } => {
                let lt = self.check_expr(left)?;
                let rt = self.check_expr(right)?;
                self.check_binary(*op, lt, rt, *line, *column)
            }
        }
    }

    fn check_binary(
        &mut self,
        op: BinOp,
        lt: Type,
        rt: Type,
        line: usize,
        column: usize,
    ) -> Option<Type> {
        match op {
            BinOp::Add => {
                if is_numeric(lt) && is_numeric(rt) {
                    Some(widen_numeric(lt, rt))
                } else if lt == Type::Chaine && rt == Type::Chaine {
                    Some(Type::Chaine)
                } else {
                    self.bin_error(op, lt, rt, line, column);
                    None
                }
            }
            BinOp::Sub | BinOp::Mul => {
                if is_numeric(lt) && is_numeric(rt) {
                    Some(widen_numeric(lt, rt))
                } else {
                    self.bin_error(op, lt, rt, line, column);
                    None
                }
            }
            BinOp::Div => {
                if is_numeric(lt) && is_numeric(rt) {
                    Some(Type::Reel)
                } else {
                    self.bin_error(op, lt, rt, line, column);
                    None
                }
            }
            BinOp::Mod | BinOp::IntDiv => {
                if lt == Type::Entier && rt == Type::Entier {
                    Some(Type::Entier)
                } else {
                    self.error(
                        format!(
                            "l'opérateur `{}` nécessite deux opérandes `Entier`, trouvés `{}` et `{}`",
                            if op == BinOp::Mod { "Mod" } else { "Div" },
                            lt.name(),
                            rt.name()
                        ),
                        line,
                        column,
                    );
                    None
                }
            }
            BinOp::Eq | BinOp::Ne => {
                if compatible_for_equality(lt, rt) {
                    Some(Type::Booleen)
                } else {
                    self.error(
                        format!(
                            "comparaison impossible entre `{}` et `{}`",
                            lt.name(),
                            rt.name()
                        ),
                        line,
                        column,
                    );
                    None
                }
            }
            BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => {
                if is_numeric(lt) && is_numeric(rt) {
                    Some(Type::Booleen)
                } else {
                    self.error(
                        format!(
                            "la comparaison d'ordre ne s'applique qu'aux types numériques, trouvés `{}` et `{}`",
                            lt.name(),
                            rt.name()
                        ),
                        line,
                        column,
                    );
                    None
                }
            }
            BinOp::And | BinOp::Or => {
                if lt == Type::Booleen && rt == Type::Booleen {
                    Some(Type::Booleen)
                } else {
                    self.error(
                        format!(
                            "l'opérateur logique `{}` nécessite deux opérandes `Booléen`, trouvés `{}` et `{}`",
                            if op == BinOp::And { "Et" } else { "Ou" },
                            lt.name(),
                            rt.name()
                        ),
                        line,
                        column,
                    );
                    None
                }
            }
        }
    }

    fn bin_error(&mut self, op: BinOp, lt: Type, rt: Type, line: usize, column: usize) {
        let op_str = match op {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            _ => "?",
        };
        self.error(
            format!(
                "l'opérateur `{}` ne s'applique pas aux types `{}` et `{}`",
                op_str,
                lt.name(),
                rt.name()
            ),
            line,
            column,
        );
    }

    fn error(&mut self, message: String, line: usize, column: usize) {
        self.errors.push(SemanticError {
            message,
            line,
            column,
        });
    }


    /// Validate `name[indices...]` as an lvalue or rvalue.
    /// Returns the element's scalar type on success (Some), or `None` if `name`
    /// is undeclared or not an array. Indices are checked in all cases so we
    /// collect every error in one pass.
    fn check_index_target(
        &mut self,
        name: &str,
        indices: &[Expr],
        line: usize,
        column: usize,
    ) -> Option<Type> {
        match self.check_index_target_full(name, indices, line, column)? {
            VarType::Scalar(t) => Some(t),
            VarType::FixedString(_) => Some(Type::Chaine),
            VarType::Array { .. } => {
                self.error(
                    "accès à un tableau imbriqué non supporté en contexte scalaire".to_string(),
                    line, column,
                );
                None
            }
            VarType::Record(_) => {
                self.error(
                    "accès à un enregistrement en contexte scalaire (utilisez `[...].champ`)".to_string(),
                    line, column,
                );
                None
            }
        }
    }


    fn check_index_target_full(
        &mut self,
        name: &str,
        indices: &[Expr],
        line: usize,
        column: usize,
    ) -> Option<VarType> {
        let var_ty = match self.lookup(name) {
            Some(v) => v,
            None => {
                self.error(format!("variable `{}` non déclarée", name), line, column);
                return None;
            }
        };

        // String special case
        if let VarType::Scalar(Type::Chaine) | VarType::FixedString(_) = &var_ty {
            if indices.len() != 1 {
                self.error(
                    format!(
                        "une chaîne s'indexe avec exactement 1 indice, {} fourni{}",
                        indices.len(),
                        if indices.len() > 1 { "s" } else { "" },
                    ),
                    line, column,
                );
            }
            for idx in indices {
                if let Some(t) = self.check_expr(idx) {
                    if t != Type::Entier {
                        self.error(
                            format!("un indice de chaîne doit être de type `Entier`, trouvé `{}`", t.name()),
                            line, column,
                        );
                    }
                }
            }
            return Some(VarType::Scalar(Type::Chaine));
        }

        let (element, bounds) = match var_ty {
            VarType::Array { element, bounds } => (element, bounds),
            VarType::Scalar(_) => {
                self.error(
                    format!("`{}` est une variable scalaire et ne peut pas être indexée", name),
                    line, column,
                );
                return None;
            }
            VarType::Record(_) => {
                self.error(
                    format!("`{}` est un enregistrement et ne peut pas être indexé", name),
                    line, column,
                );
                return None;
            }
            VarType::FixedString(_) => unreachable!("handled above"),
        };

        if indices.len() != bounds.len() {
            self.error(
                format!(
                    "le tableau `{}` attend {} indice{}, {} fourni{}",
                    name,
                    bounds.len(),
                    if bounds.len() > 1 { "s" } else { "" },
                    indices.len(),
                    if indices.len() > 1 { "s" } else { "" },
                ),
                line, column,
            );
        }

        for idx in indices {
            if let Some(t) = self.check_expr(idx) {
                if t != Type::Entier {
                    self.error(
                        format!("un indice de tableau doit être de type `Entier`, trouvé `{}`", t.name()),
                        line, column,
                    );
                }
            }
        }

        Some((*element).clone())
    }



    fn check_call_args(
        &mut self,
        name: &str,
        sig: &FunctionSig,
        args: &[Expr],
        line: usize,
        column: usize,
    ) {
        if args.len() != sig.params.len() {
            self.error(
                format!(
                    "`{}` attend {} argument{}, {} fourni{}",
                    name,
                    sig.params.len(),
                    if sig.params.len() > 1 { "s" } else { "" },
                    args.len(),
                    if args.len() > 1 { "s" } else { "" },
                ),
                line,
                column,
            );
            return;
        }

        for (i, (arg, (_, param_ty, is_var))) in args.iter().zip(&sig.params).enumerate() {

            if *is_var {
                match arg {
                    Expr::Ident { .. } | Expr::Index { .. } | Expr::Field { .. } => {}
                    _ => {
                        self.error(
                            format!(
                                "argument {} : une variable, un élément de tableau ou un champ est attendu (paramètre VAR)",
                                i + 1
                            ),
                            line,
                            column,
                        );
                    }
                }
            }

            match (param_ty, arg) {
                (VarType::Record(expected), _) => {
                    match self.resolve_expr_var_type(arg) {
                        Some(VarType::Record(actual)) => {
                            if &actual != expected {
                                self.error(
                                    format!(
                                        "argument {} : type d'enregistrement incompatible (champs différents)",
                                        i + 1
                                    ),
                                    line,
                                    column,
                                );
                            }
                        }
                        Some(other) => {
                            self.error(
                                format!(
                                    "argument {} : un enregistrement est attendu, trouvé `{}`",
                                    i + 1,
                                    other.name()
                                ),
                                line,
                                column,
                            );
                        }
                        None => {
                            self.error(
                                format!(
                                    "argument {} : le passage d'enregistrements en paramètre n'est pas encore supporté",
                                    i + 1
                                ),
                                line,
                                column,
                            );
                        }
                    }
                }
                (VarType::Array { element, bounds }, Expr::Ident { name: vname, line: vl, column: vc }) => {
                    match self.lookup(vname) {
                        Some(VarType::Record(_)) => self.error(
                            format!("argument {} : un tableau est attendu, `{}` est un enregistrement", i + 1, vname),
                            *vl,
                            *vc,
                        ),
                        
                        Some(VarType::Array { element: e2, bounds: b2 }) => {
                            if *element != e2 || bounds != &b2 {
                                self.error(
                                    format!(
                                        "argument {} : un tableau différent est attendu pour `{}`",
                                        i + 1,
                                        vname
                                    ),
                                    *vl,
                                    *vc,
                                );
                            }
                        }
                        Some(VarType::Scalar(_)) => self.error(
                            format!("argument {} : un tableau est attendu, `{}` est scalaire", i + 1, vname),
                            *vl,
                            *vc,
                        ),
                        Some(VarType::FixedString(_)) => self.error(                    // ← add
                            format!("argument {} : un tableau est attendu, `{}` est une chaîne", i + 1, vname),
                            *vl, *vc,
                        ),
                        None => self.error(
                            format!("variable `{}` non déclarée", vname),
                            *vl,
                            *vc,
                        ),
                    }
                }
                (VarType::FixedString(n), _) => {
                    if let Some(t) = self.check_expr(arg) {
                        if !is_assignable(t, Type::Chaine) {
                            self.error(
                                format!(
                                    "argument {} : `Chaîne` attendu, trouvé `{}`",
                                    i + 1,
                                    t.name()
                                ),
                                line,
                                column,
                            );
                        }
                    }
                    if let Expr::Str(s) = arg {
                        if s.chars().count() > *n {
                            self.error(
                                format!(
                                    "argument {} : chaîne trop longue ({} caractères pour capacité {})",
                                    i + 1,
                                    s.chars().count(),
                                    n
                                ),
                                line,
                                column,
                            );
                        }
                    }
                }
                (VarType::Scalar(ty), _) => {
                    if let Some(t) = self.check_expr(arg) {
                        if !is_assignable(t, *ty) {
                            self.error(
                                format!(
                                    "argument {} : `{}` attendu, trouvé `{}`",
                                    i + 1,
                                    ty.name(),
                                    t.name()
                                ),
                                line,
                                column,
                            );
                        }
                    }
                }
                (VarType::Array { .. }, _) => self.error(
                    format!("argument {} : un tableau nommé est attendu", i + 1),
                    line,
                    column,
                ),
            }
        }
    }


    fn resolve_var_type_ref(
        &mut self,
        ty: &VarTypeRef,
        line: usize,
        column: usize,
    ) -> Option<VarType> {
        match ty {
            VarTypeRef::FixedString(n) => Some(VarType::FixedString(*n)),
            VarTypeRef::Scalar(TypeRef::Builtin(t)) => Some(VarType::Scalar(*t)),
            VarTypeRef::Scalar(TypeRef::Named(n)) => match self.type_aliases.get(n).cloned() {
                Some(vt) => Some(vt),
                None => {
                    self.error(format!("type `{}` non déclaré", n), line, column);
                    None
                }
            },
            VarTypeRef::Array { element, bounds } => {
                let elem: VarType = match element {
                    TypeRef::Builtin(t) => VarType::Scalar(*t),
                    TypeRef::Named(n) => match self.type_aliases.get(n).cloned() {
                        Some(VarType::Array { .. }) => {
                            self.error(
                                format!(
                                    "les tableaux imbriqués ne sont pas supportés (`{}` est déjà un tableau)",
                                    n
                                ),
                                line, column,
                            );
                            return None;
                        }
                        Some(VarType::Record(_)) => {
                            // Arrays of records are the whole point of Chapitre 8 — allow
                            self.type_aliases.get(n).cloned().unwrap()
                        }
                        Some(vt) => vt,
                        None => {
                            self.error(format!("type `{}` non déclaré", n), line, column);
                            return None;
                        }
                    },
                };

                let mut total: i128 = 1;
                for (lo, hi) in bounds {
                    if lo > hi {
                        self.error(
                            format!(
                                "bornes invalides dans le tableau : {} .. {} (borne inférieure > borne supérieure)",
                                lo, hi
                            ),
                            line, column,
                        );
                        return None;
                    }
                    total = total.saturating_mul((hi - lo + 1) as i128);
                }
                if total > 10_000_000 {
                    self.error(
                        format!("tableau trop grand : {} éléments (limite 10 000 000)", total),
                        line, column,
                    );
                    return None;
                }
                Some(VarType::Array { element: Box::new(elem), bounds: bounds.clone() })
            }
            VarTypeRef::Record(def) => {
                let mut fields: Vec<(String, VarType)> = Vec::new();
                for field in &def.fields {
                    // Reject arrays and nested records as fields
                    match &field.ty {
                        VarTypeRef::Array { .. } => {
                            self.error(
                                format!("le champ `{}` ne peut pas être un tableau", field.name),
                                field.line, field.column,
                            );
                            continue;
                        }
                        VarTypeRef::Record(_) => {
                            self.error(
                                format!("les enregistrements imbriqués ne sont pas supportés (champ `{}`)", field.name),
                                field.line, field.column,
                            );
                            continue;
                        }
                        VarTypeRef::FixedString(n) => {
                            fields.push((field.name.clone(), VarType::FixedString(*n)));
                        }
                        VarTypeRef::Scalar(TypeRef::Builtin(t)) => {
                            fields.push((field.name.clone(), VarType::Scalar(*t)));
                        }
                        VarTypeRef::Scalar(TypeRef::Named(n)) => {
                            match self.type_aliases.get(n).cloned() {
                                Some(VarType::Record(_)) => {
                                    self.error(
                                        format!(
                                            "le champ `{}` ne peut pas être un enregistrement (enregistrements imbriqués non supportés)",
                                            field.name
                                        ),
                                        field.line, field.column,
                                    );
                                }
                                Some(VarType::Array { .. }) => {
                                    self.error(
                                        format!("le champ `{}` ne peut pas être un tableau (via alias `{}`)", field.name, n),
                                        field.line, field.column,
                                    );
                                }
                                Some(vt) => fields.push((field.name.clone(), vt)),
                                None => {
                                    self.error(format!("type `{}` non déclaré", n), field.line, field.column);
                                }
                            }
                        }
                    }
                }
                Some(VarType::Record(RecordType { fields }))
            }
        }
    }


    fn register_global_constants(&mut self, consts: &[ConstDecl]) {
        for c in consts {
            let ty = match &c.ty {
                TypeRef::Builtin(t) => Some(*t),
                TypeRef::Named(n) => match self.type_aliases.get(n).cloned() {
                    Some(VarType::Scalar(t)) => Some(t),
                    Some(VarType::Array { .. }) => {
                        self.error(
                            "le type d'une constante ne peut pas être un tableau".to_string(),
                            c.line,
                            c.column,
                        );
                        None
                    }
                    Some(VarType::FixedString(_)) => Some(Type::Chaine),
                    Some(VarType::Record(_)) => {
                        self.error(
                            "le type d'une constante ne peut pas être un enregistrement".to_string(),
                            c.line,
                            c.column,
                        );
                        None
                    }
                    None => {
                        self.error(format!("type `{}` non déclaré", n), c.line, c.column);
                        None
                    }
                },
            };
            let Some(ty) = ty else { continue };

            let val_ty = const_literal_type(&c.value);
            if !is_assignable(val_ty, ty) {
                self.error(
                    format!(
                        "valeur de type `{}` incompatible avec la constante `{}` de type `{}`",
                        val_ty.name(),
                        c.name,
                        ty.name()
                    ),
                    c.line,
                    c.column,
                );
                continue;
            }

            if self.globals.contains_key(&c.name) {
                self.error(
                    format!("`{}` est déjà déclaré", c.name),
                    c.line,
                    c.column,
                );
                continue;
            }

            self.globals.insert(
                c.name.clone(),
                FrameEntry {
                    ty: VarType::Scalar(ty),
                    is_constant: true,
                },
            );
            self.globals_pos.insert(c.name.clone(), (c.line, c.column));
        }
    }

    fn register_local_constants(&mut self, consts: &[ConstDecl]) {
        for c in consts {
            let ty = match &c.ty {
                TypeRef::Builtin(t) => Some(*t),
                TypeRef::Named(n) => match self.type_aliases.get(n).cloned() {
                    Some(VarType::Scalar(t)) => Some(t),
                    Some(VarType::Array { .. }) => {
                        self.error(
                            "le type d'une constante ne peut pas être un tableau".to_string(),
                            c.line,
                            c.column,
                        );
                        None
                    }
                    Some(VarType::FixedString(_)) => Some(Type::Chaine),
                    Some(VarType::Record(_)) => {
                        self.error(
                            "le type d'une constante ne peut pas être un enregistrement".to_string(),
                            c.line,
                            c.column,
                        );
                        None
                    }
                    None => {
                        self.error(format!("type `{}` non déclaré", n), c.line, c.column);
                        None
                    }
                },
            };
            let Some(ty) = ty else { continue };

            let val_ty = const_literal_type(&c.value);
            if !is_assignable(val_ty, ty) {
                self.error(
                    format!(
                        "valeur de type `{}` incompatible avec la constante `{}` de type `{}`",
                        val_ty.name(),
                        c.name,
                        ty.name()
                    ),
                    c.line,
                    c.column,
                );
                continue;
            }

            if self.locals.contains_key(&c.name) {
                self.error(
                    format!("`{}` est déjà déclaré dans cette fonction", c.name),
                    c.line,
                    c.column,
                );
                continue;
            }

            self.locals.insert(
                c.name.clone(),
                FrameEntry {
                    ty: VarType::Scalar(ty),
                    is_constant: true,
                },
            );
        }
    }


    fn check_builtin_call(
        &mut self,
        name: &str,
        sig: &BuiltinSig,
        args: &[Expr],
        line: usize,
        column: usize,
    ) -> Option<Type> {
        if args.len() < sig.min_args || args.len() > sig.max_args {
            let range = if sig.min_args == sig.max_args {
                format!("{}", sig.min_args)
            } else {
                format!("{} à {}", sig.min_args, sig.max_args)
            };
            self.error(
                format!(
                    "`{}` attend {} argument{}, {} fourni{}",
                    name,
                    range,
                    if sig.max_args > 1 { "s" } else { "" },
                    args.len(),
                    if args.len() > 1 { "s" } else { "" },
                ),
                line,
                column,
            );
        }

        let mut arg_types: Vec<Option<Type>> = Vec::with_capacity(args.len());
        for (i, arg) in args.iter().enumerate() {
            let kind = sig.arg_kinds.get(i).copied().unwrap_or(ArgKind::Any);

            if sig.mutated_arg == Some(i) && !matches!(arg, Expr::Ident { .. }) {
                self.error(
                    format!(
                        "argument {} : une variable est attendue (modifiée en place)",
                        i + 1
                    ),
                    line,
                    column,
                );
            }

            let t = self.check_expr(arg);
            if let Some(ty) = t {
                let ok = match kind {
                    ArgKind::Num => is_numeric(ty),
                    ArgKind::Int => ty == Type::Entier,
                    ArgKind::Str => ty == Type::Chaine,
                    ArgKind::Bool => ty == Type::Booleen,
                    ArgKind::Any => true,
                };
                if !ok {
                    self.error(
                        format!(
                            "argument {} : `{}` attendu, trouvé `{}`",
                            i + 1,
                            builtins::kind_name(kind),
                            ty.name()
                        ),
                        line,
                        column,
                    );
                }
            }
            arg_types.push(t);
        }

        match sig.ret {
            RetType::None => None,
            RetType::Fixed(t) => Some(t),
            RetType::Numeric => {
                let all_int = arg_types.iter().all(|t| match t {
                    Some(Type::Reel) => false,
                    _ => true,
                });
                Some(if all_int { Type::Entier } else { Type::Reel })
            }
        }
    }


    /// Returns the *full* type (including Record) of an expression.
    /// Used by field access, which needs to see record types that `check_expr`
    /// unwraps to scalars.
    fn resolve_expr_var_type(&mut self, expr: &Expr) -> Option<VarType> {
        match expr {
            Expr::Ident { name, line, column } => match self.lookup(name) {
                Some(vt) => Some(vt),
                None => {
                    self.error(format!("variable `{}` non déclarée", name), *line, *column);
                    None
                }
            },
            Expr::Index { name, indices, line, column } => {
                self.check_index_target_full(name, indices, *line, *column)
            }
            Expr::Field { base, field, line, column } => {
                let base_ty = self.resolve_expr_var_type(base)?;
                match base_ty {
                    VarType::Record(rt) => match rt.fields.iter().find(|(n, _)| n == field) {
                        Some((_, t)) => Some(t.clone()),
                        None => {
                            self.error(
                                format!("champ `{}` introuvable", field),
                                *line, *column,
                            );
                            None
                        }
                    },
                    _ => {
                        self.error(
                            format!("accès au champ `{}` sur une valeur non-enregistrement", field),
                            *line, *column,
                        );
                        None
                    }
                }
            }
            _ => self.check_expr(expr).map(VarType::Scalar),
        }
    }

}

// ----- Type predicates -----

fn is_numeric(t: Type) -> bool {
    matches!(t, Type::Entier | Type::Reel)
}

fn const_literal_type(v: &ConstLiteral) -> Type {
    match v {
        ConstLiteral::Int(_) => Type::Entier,
        ConstLiteral::Real(_) => Type::Reel,
        ConstLiteral::Str(_) => Type::Chaine,
        ConstLiteral::Bool(_) => Type::Booleen,
    }
}

fn widen_numeric(a: Type, b: Type) -> Type {
    if a == Type::Reel || b == Type::Reel {
        Type::Reel
    } else {
        Type::Entier
    }
}

fn is_assignable(from: Type, to: Type) -> bool {
    from == to || (from == Type::Entier && to == Type::Reel)
}

fn compatible_for_equality(a: Type, b: Type) -> bool {
    a == b || (is_numeric(a) && is_numeric(b))
}

fn case_value_type(v: &CaseValue) -> Type {
    match v {
        CaseValue::Int(_) => Type::Entier,
        CaseValue::Real(_) => Type::Reel,
        CaseValue::Str(_) => Type::Chaine,
        CaseValue::Bool(_) => Type::Booleen,
    }
}

fn case_values_equal(a: &CaseValue, b: &CaseValue) -> bool {
    match (a, b) {
        (CaseValue::Int(x), CaseValue::Int(y)) => x == y,
        (CaseValue::Real(x), CaseValue::Real(y)) => x == y,
        (CaseValue::Int(x), CaseValue::Real(y)) | (CaseValue::Real(y), CaseValue::Int(x)) => {
            (*x as f64) == *y
        }
        (CaseValue::Str(x), CaseValue::Str(y)) => x == y,
        (CaseValue::Bool(x), CaseValue::Bool(y)) => x == y,
        _ => false,
    }
}

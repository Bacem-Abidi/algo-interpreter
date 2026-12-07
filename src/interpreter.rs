use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Write};

use crate::ast::*;
use crate::value::{default_for_var_type,  Value};
use crate::builtins;

const MAX_CALL_DEPTH: usize = 10_000;


pub enum LValue {
    Var(String),
    Index { name: String, indices: Vec<i64> },
    Field { base: Box<LValue>, field: String },
}

#[derive(Debug)]
pub struct RuntimeError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ligne {}, colonne {} : {}",
            self.line, self.column, self.message
        )
    }
}

impl std::error::Error for RuntimeError {}

/// Result of executing a block: either it fell off the end, or a `Retourner`
/// bubbled up. This will matter once user-defined functions are added.
pub enum Flow {
    Normal,
    Return(Value),
}

struct Frame {
    vars: HashMap<String, Value>,
    types: HashMap<String, VarType>,
    consts: std::collections::HashSet<String>,
}

pub struct Interpreter {
    globals: HashMap<String, Value>,
    global_consts: std::collections::HashSet<String>,
    globals_types: HashMap<String, VarType>,
    type_aliases: HashMap<String, VarType>,
    functions: HashMap<String, Function>,
    frames: Vec<Frame>,
    input: Box<dyn BufRead>,
    output: Box<dyn Write>,
}

impl Interpreter {
    /// Interpreter wired to real stdin/stdout.
    pub fn new() -> Self {
        Self {
            globals: HashMap::new(),
            global_consts: std::collections::HashSet::new(),
            globals_types: HashMap::new(),
            type_aliases: HashMap::new(),
            functions: HashMap::new(),
            frames: Vec::new(),
            input: Box::new(BufReader::new(io::stdin())),
            output: Box::new(io::stdout()),
        }
    }

    /// Interpreter wired to arbitrary streams — used in tests.
    pub fn with_io(input: Box<dyn BufRead>, output: Box<dyn Write>) -> Self {
        Self {
            globals: HashMap::new(),
            global_consts: std::collections::HashSet::new(),
            globals_types: HashMap::new(),
            type_aliases: HashMap::new(),
            functions: HashMap::new(),
            frames: Vec::new(),
            input,
            output,
        }
    }

    pub fn run(&mut self, program: &Program) -> Result<(), RuntimeError> {
        
        let mut all_aliases: Vec<&TypeAlias> = Vec::new();
        
        if let Some(algo) = &program.algorithm {
            all_aliases.extend(&algo.types);
        }

        // Register global constants
        if let Some(algo) = &program.algorithm {
            for c in &algo.constants {
                let ty = self.resolve_const_type(&c.ty, c.line, c.column)?;
                let v = Self::const_literal_to_value(&c.value, ty);
                self.globals.insert(c.name.clone(), v);
                self.globals_types.insert(c.name.clone(), VarType::Scalar(ty));
                self.global_consts.insert(c.name.clone());
            }
        }

        for f in &program.functions {
            all_aliases.extend(&f.types);
        }

        for alias in all_aliases {
            if self.type_aliases.contains_key(&alias.name) {
                continue; // checker already errored
            }
            if let Ok(vt) = self.resolve_var_type_ref(&alias.ty, alias.line, alias.column) {
                self.type_aliases.insert(alias.name.clone(), vt);
            }
        }

        for f in &program.functions {
            self.functions.insert(f.name.clone(), f.clone());
        }

        let algo = program.algorithm.as_ref().ok_or_else(|| RuntimeError {
            message: "aucun algorithme principal trouvé".to_string(),
            line: 0,
            column: 0,
        })?;

        for decl in &algo.variables {
            let resolved = self.resolve_var_type_ref(&decl.ty, decl.line, decl.column)?;
            for name in &decl.names {
                // let v = match &resolved {
                //     VarType::Scalar(t) => Value::default_for(*t),
                //     VarType::Array { element, bounds } => {
                //         Value::Array(ArrayValue::new(*element, bounds.clone()))
                //     }
                //     VarType::Record(_) => default_for_var_type(&decl.ty),
                //     VarType::FixedString(_) => Value::Str(String::new()),
                // };
                let v = default_for_var_type(&resolved);
                self.globals.insert(name.clone(), v);
                self.globals_types.insert(name.clone(), resolved.clone());
            }
        }

        match self.exec_block(&algo.body)? {
            Flow::Normal => Ok(()),
            Flow::Return(_) => Err(RuntimeError {
                message: "`Retourner` en dehors d'une fonction".to_string(),
                line: 0,
                column: 0,
            }),
        }
    }

    // ----- Statements -----

    fn exec_block(&mut self, stmts: &[Stmt]) -> Result<Flow, RuntimeError> {
        for stmt in stmts {
            match self.exec_stmt(stmt)? {
                Flow::Normal => {}
                flow => return Ok(flow),
            }
        }
        Ok(Flow::Normal)
    }

    fn exec_stmt(&mut self, stmt: &Stmt) -> Result<Flow, RuntimeError> {
        match stmt {
            Stmt::Assign { target, value, line, column } => {
                let v = self.eval_expr(value)?;
                self.assign(target, v, *line, *column)?;
                Ok(Flow::Normal)
            }

            Stmt::Selon {
                expr,
                cases,
                otherwise,
                ..
            } => {
                let v = self.eval_expr(expr)?;
                for branch in cases {
                    for cv in &branch.values {
                        if values_equal(&cv.to_value(), &v) {
                            return self.exec_block(&branch.body);
                        }
                    }
                }
                match otherwise {
                    Some(other) => self.exec_block(other),
                    None => Ok(Flow::Normal),
                }
            }

            Stmt::If {
                condition,
                then_block,
                else_block,
                ..
            } => {
                if self.eval_bool(condition)? {
                    self.exec_block(then_block)
                } else if let Some(eb) = else_block {
                    self.exec_block(eb)
                } else {
                    Ok(Flow::Normal)
                }
            }

            Stmt::While {
                condition, body, ..
            } => {
                while self.eval_bool(condition)? {
                    match self.exec_block(body)? {
                        Flow::Normal => {}
                        flow => return Ok(flow),
                    }
                }
                Ok(Flow::Normal)
            }

            Stmt::Repeat {
                body, condition, ..
            } => {
                loop {
                    match self.exec_block(body)? {
                        Flow::Normal => {}
                        flow => return Ok(flow),
                    }
                    if self.eval_bool(condition)? {
                        break;
                    }
                }
                Ok(Flow::Normal)
            }

            Stmt::For {
                var,
                start,
                end,
                body,
                line,
                column,
            } => {
                let start_val = self.eval_int(start)?;
                let end_val = self.eval_int(end)?;
                let mut i = start_val;
                while i <= end_val {
                    self.set_var(var, Value::Int(i))?;
                    match self.exec_block(body)? {
                        Flow::Normal => {}
                        flow => return Ok(flow),
                    }
                    i = i.checked_add(1).ok_or_else(|| RuntimeError {
                        message: "débordement de la variable de boucle".to_string(),
                        line: *line,
                        column: *column,
                    })?;
                }
                Ok(Flow::Normal)
            }

            Stmt::Write { args, .. } => {
                for arg in args {
                    let v = self.eval_expr(arg)?;
                    write!(self.output, "{}", v).map_err(io_err)?;
                }
                writeln!(self.output).map_err(io_err)?;
                self.output.flush().map_err(io_err)?;
                Ok(Flow::Normal)
            }

            Stmt::Read { targets, line, column } => {
                for target in targets {
                    match target {
                        AssignTarget::Var(name) => {
                            let ty = self.get_type(name).cloned().ok_or_else(|| RuntimeError {
                                message: format!("variable `{}` non déclarée", name),
                                line: *line,
                                column: *column,
                            })?;
                            match ty {
                                VarType::Scalar(t) => {
                                    let raw = self.read_line(*line, *column)?;
                                    let v = parse_input(&raw, t).ok_or_else(|| RuntimeError {
                                        message: format!(
                                            "impossible de lire `{}` comme `{}` depuis \"{}\"",
                                            name, t.name(), raw
                                        ),
                                        line: *line,
                                        column: *column,
                                    })?;
                                    self.set_var(name, v)?;
                                }
                                VarType::Record(_) => {
                                    return Err(RuntimeError {
                                        message: format!(
                                            "`Lire` ne peut pas lire un enregistrement entier ; utilisez `Lire({}.champ)`",
                                            name
                                        ),
                                        line: *line,
                                        column: *column,
                                    });
                                }
                                VarType::FixedString(n) => {
                                    let raw = self.read_line(*line, *column)?;
                                    let len = raw.chars().count();
                                    if len > n {
                                        return Err(RuntimeError {
                                            message: format!(
                                                "saisie trop longue pour `{}` : {} caractères, capacité {}",
                                                name, len, n
                                            ),
                                            line: *line,
                                            column: *column,
                                        });
                                    }
                                    self.set_var(name, Value::Str(raw))?;
                                }
                                VarType::Array { .. } => {
                                    return Err(RuntimeError {
                                        message: "`Lire` ne peut pas lire un tableau entier"
                                            .to_string(),
                                        line: *line,
                                        column: *column,
                                    });
                                }
                            }
                        }
                        AssignTarget::Field { base, field } => {
                            // Resolve the field's scalar type
                            let field_ty = self.resolve_field_type(base, field, *line, *column)?;
                            let scalar_ty = match &field_ty {
                                VarType::Scalar(t) => *t,
                                VarType::FixedString(_) => Type::Chaine,
                                _ => {
                                    return Err(RuntimeError {
                                        message: format!(
                                            "`Lire` ne peut pas lire un champ de type complexe (`{}`)",
                                            field
                                        ),
                                        line: *line,
                                        column: *column,
                                    });
                                }
                            };
                            let raw = self.read_line(*line, *column)?;
                            let v = parse_input(&raw, scalar_ty).ok_or_else(|| RuntimeError {
                                message: format!(
                                    "impossible de lire `{}` comme `{}` depuis \"{}\"",
                                    field,
                                    scalar_ty.name(),
                                    raw
                                ),
                                line: *line,
                                column: *column,
                            })?;
                            self.assign(target, v, *line, *column)?;
                        }
                        AssignTarget::Index { name, .. } => {
                            let scalar_ty = match self.get_var(name) {
                                Some(Value::Array(a)) => match a.element.as_ref() {
                                    VarType::Scalar(t) => *t,
                                    VarType::FixedString(_) => Type::Chaine,
                                    VarType::Record(_) | VarType::Array { .. } => {
                                        return Err(RuntimeError {
                                            message: format!(
                                                "`{}[...]` est de type complexe ; utilisez `.champ`",
                                                name
                                            ),
                                            line: *line,
                                            column: *column,
                                        });
                                    }
                                },
                                Some(Value::Str(_)) => Type::Chaine,
                                _ => {
                                    return Err(RuntimeError {
                                        message: format!("`{}` n'est pas indexable", name),
                                        line: *line,
                                        column: *column,
                                    });
                                }
                            };
                            let raw = self.read_line(*line, *column)?;
                            let v = parse_input(&raw, scalar_ty).ok_or_else(|| RuntimeError {
                                message: format!(
                                    "impossible de lire un élément de `{}` comme `{}` depuis \"{}\"",
                                    name,
                                    scalar_ty.name(),
                                    raw
                                ),
                                line: *line,
                                column: *column,
                            })?;
                            self.assign(target, v, *line, *column)?;
                        }
                    }
                }
                Ok(Flow::Normal)
            }

            Stmt::CallStmt { name, args, line, column } => {
                if let Some(sig) = builtins::lookup(name) {
                    if sig.ret == builtins::RetType::None {
                        let mut arg_vals: Vec<Value> = args
                            .iter()
                            .map(|a| self.eval_expr(a))
                            .collect::<Result<_, _>>()?;
                        builtins::execute_procedure(name, &mut arg_vals, *line, *column)?;

                        // Write back mutated arg (var only — checker enforced)
                        if let Some(idx) = sig.mutated_arg {
                            if let Expr::Ident { name: var_name, .. } = &args[idx] {
                                self.set_var(var_name, arg_vals[idx].clone())?;
                            }
                        }
                        return Ok(Flow::Normal);
                    }
                }
                self.call(name, args, *line, *column)?;
                Ok(Flow::Normal)
            }

            Stmt::Return { value, .. } => {
                let v = match value {
                    Some(e) => self.eval_expr(e)?,
                    None => Value::Bool(false),
                };
                Ok(Flow::Return(v))
            }
        }
    }

    // ----- Expressions -----

    fn eval_bool(&mut self, expr: &Expr) -> Result<bool, RuntimeError> {
        match self.eval_expr(expr)? {
            Value::Bool(b) => Ok(b),
            _ => Err(RuntimeError {
                message: "expression booléenne attendue".to_string(),
                line: 0,
                column: 0,
            }),
        }
    }

    fn eval_int(&mut self, expr: &Expr) -> Result<i64, RuntimeError> {
        match self.eval_expr(expr)? {
            Value::Int(n) => Ok(n),
            _ => Err(RuntimeError {
                message: "entier attendu".to_string(),
                line: 0,
                column: 0,
            }),
        }
    }

    fn eval_expr(&mut self, expr: &Expr) -> Result<Value, RuntimeError> {
        match expr {
            Expr::Integer(n) => Ok(Value::Int(*n)),
            Expr::Real(x) => Ok(Value::Real(*x)),
            Expr::Str(s) => Ok(Value::Str(s.clone())),
            Expr::Bool(b) => Ok(Value::Bool(*b)),

            Expr::Ident { name, line, column } => self
                .get_var(name)
                .cloned()
                .ok_or_else(|| RuntimeError {
                    message: format!("variable `{}` non initialisée", name),
                    line: *line,
                    column: *column,
                }),

            Expr::Field { base, field, line, column } => {
                let base_val = self.eval_expr(base)?;
                match base_val {
                    Value::Record(rv) => rv
                        .fields
                        .iter()
                        .find(|(n, _)| n == field)
                        .map(|(_, v)| v.clone())
                        .ok_or_else(|| RuntimeError {
                            message: format!("champ `{}` introuvable", field),
                            line: *line, column: *column,
                        }),
                    _ => Err(RuntimeError {
                        message: "accès à un champ sur une valeur qui n'est pas un enregistrement".to_string(),
                        line: *line, column: *column,
                    }),
                }
            }

            Expr::Index { name, indices, line, column } => {
                let idx_vals = self.eval_indices(indices)?;
                let var = self.get_var(name).cloned().ok_or_else(|| RuntimeError {
                    message: format!("variable `{}` non déclarée", name),
                    line: *line,
                    column: *column,
                })?;
                match var {
                    Value::Array(a) => {
                        let flat = a.flat_index(&idx_vals).map_err(|msg| RuntimeError {
                            message: format!("`{}` : {}", name, msg),
                            line: *line,
                            column: *column,
                        })?;
                        Ok(a.data[flat].clone())
                    }
                    Value::Str(s) => {
                        let i = idx_vals.first().copied().unwrap_or(0);
                        let chars: Vec<char> = s.chars().collect();
                        if i < 1 || (i as usize) > chars.len() {
                            return Err(RuntimeError {
                                message: format!(
                                    "indice {} hors bornes pour la chaîne `{}` (longueur {})",
                                    i,
                                    name,
                                    chars.len()
                                ),
                                line: *line,
                                column: *column,
                            });
                        }
                        Ok(Value::Str(chars[(i - 1) as usize].to_string()))
                    }
                    _ => Err(RuntimeError {
                        message: format!("`{}` n'est pas indexable", name),
                        line: *line,
                        column: *column,
                    }),
                }
            }

            Expr::Call { name, args, line, column } => {
                if let Some(sig) = builtins::lookup(name) {
                    if sig.ret != builtins::RetType::None {
                        let arg_vals: Vec<Value> = args
                            .iter()
                            .map(|a| self.eval_expr(a))
                            .collect::<Result<_, _>>()?;
                        return builtins::execute_function(name, &arg_vals, *line, *column);
                    }
                }
                self.call(name, args, *line, *column)
            }


            Expr::Unary {
                op,
                operand,
                line,
                column,
            } => {
                let v = self.eval_expr(operand)?;
                match (op, v) {
                    (UnOp::Neg, Value::Int(n)) => Ok(Value::Int(-n)),
                    (UnOp::Neg, Value::Real(x)) => Ok(Value::Real(-x)),
                    (UnOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
                    _ => Err(RuntimeError {
                        message: "opérande invalide pour l'opérateur unaire".to_string(),
                        line: *line,
                        column: *column,
                    }),
                }
            }

            Expr::Binary {
                op,
                left,
                right,
                line,
                column,
            } => self.eval_binary(*op, left, right, *line, *column),
        }
    }

    fn eval_binary(
        &mut self,
        op: BinOp,
        left: &Expr,
        right: &Expr,
        line: usize,
        column: usize,
    ) -> Result<Value, RuntimeError> {
        // Short-circuit `Et` / `Ou` — important for expressions like `i <= n Et t[i] > 0`.
        if op == BinOp::And {
            if !self.eval_bool(left)? {
                return Ok(Value::Bool(false));
            }
            return Ok(Value::Bool(self.eval_bool(right)?));
        }
        if op == BinOp::Or {
            if self.eval_bool(left)? {
                return Ok(Value::Bool(true));
            }
            return Ok(Value::Bool(self.eval_bool(right)?));
        }

        let lv = self.eval_expr(left)?;
        let rv = self.eval_expr(right)?;

        match op {
            BinOp::Add => match (&lv, &rv) {
                (Value::Str(a), Value::Str(b)) => Ok(Value::Str(format!("{}{}", a, b))),
                (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a + b)),
                _ => Ok(Value::Real(as_real(&lv) + as_real(&rv))),
            },
            BinOp::Sub => num_op(lv, rv, |a, b| a - b, |a, b| a - b),
            BinOp::Mul => num_op(lv, rv, |a, b| a * b, |a, b| a * b),
            BinOp::Div => {
                let a = as_real(&lv);
                let b = as_real(&rv);
                if b == 0.0 {
                    return Err(div_zero(line, column));
                }
                Ok(Value::Real(a / b))
            }
            BinOp::IntDiv => {
                let a = as_int(&lv);
                let b = as_int(&rv);
                if b == 0 {
                    return Err(div_zero(line, column));
                }
                Ok(Value::Int(a / b))
            }
            BinOp::Mod => {
                let a = as_int(&lv);
                let b = as_int(&rv);
                if b == 0 {
                    return Err(div_zero(line, column));
                }
                Ok(Value::Int(a % b))
            }
            BinOp::Eq => Ok(Value::Bool(values_equal(&lv, &rv))),
            BinOp::Ne => Ok(Value::Bool(!values_equal(&lv, &rv))),
            BinOp::Lt => Ok(Value::Bool(as_real(&lv) < as_real(&rv))),
            BinOp::Gt => Ok(Value::Bool(as_real(&lv) > as_real(&rv))),
            BinOp::Le => Ok(Value::Bool(as_real(&lv) <= as_real(&rv))),
            BinOp::Ge => Ok(Value::Bool(as_real(&lv) >= as_real(&rv))),
            BinOp::And | BinOp::Or => unreachable!("handled above"),
        }
    }

    fn read_line(&mut self, line: usize, column: usize) -> Result<String, RuntimeError> {
        let mut buf = String::new();
        let n = self.input.read_line(&mut buf).map_err(|e| RuntimeError {
            message: format!("erreur de lecture : {}", e),
            line,
            column,
        })?;
        if n == 0 {
            return Err(RuntimeError {
                message: "EOF inattendu (aucune entrée disponible)".to_string(),
                line,
                column,
            });
        }
        Ok(buf.trim_end_matches(&['\r', '\n'][..]).to_string())
    }

    fn assign(
        &mut self,
        target: &AssignTarget,
        v: Value,
        line: usize,
        column: usize,
    ) -> Result<(), RuntimeError> {
        let lv = match target {
            AssignTarget::Var(name) => LValue::Var(name.clone()),
            AssignTarget::Index { name, indices } => {
                let idx_vals = self.eval_indices(indices)?;
                LValue::Index { name: name.clone(), indices: idx_vals }
            }
            AssignTarget::Field { base, field } => {
                let base_lv = self.capture_lvalue(base, line, column)?;
                LValue::Field { base: Box::new(base_lv), field: field.clone() }
            }
        };
        self.write_lvalue(&lv, v, false)
    }

    fn call(
        &mut self,
        name: &str,
        args: &[Expr],
        line: usize,
        column: usize,
    ) -> Result<Value, RuntimeError> {
        let func = self
            .functions
            .get(name)
            .cloned()
            .ok_or_else(|| RuntimeError {
                message: format!("fonction/procédure `{}` non déclarée", name),
                line,
                column,
            })?;

        // --- 1. Evaluate arguments in the caller's frame ---
        struct ArgBinding {
            value: Value,
            writeback: Option<LValue>,
        }
        let mut bindings: Vec<ArgBinding> = Vec::with_capacity(args.len());
        for (arg, param) in args.iter().zip(&func.params) {
            if param.is_var {
                let lv = self.capture_lvalue(arg, line, column)?;
                let value = self.read_lvalue(&lv, line, column)?;
                bindings.push(ArgBinding {
                    value,
                    writeback: Some(lv),
                });
            } else {
                let resolved_param =
                    self.resolve_var_type_ref(&param.ty, param.line, param.column)?;
                let value = match (&resolved_param, arg) {
                    (VarType::Array { .. }, Expr::Ident { name: vname, line: vl, column: vc }) => {
                        self.get_var(vname).cloned().ok_or_else(|| RuntimeError {
                            message: format!("variable `{}` non déclarée", vname),
                            line: *vl,
                            column: *vc,
                        })?
                    }
                    _ => self.eval_expr(arg)?,
                };
                bindings.push(ArgBinding {
                    value,
                    writeback: None,
                });
            }
        }

        // --- 2. Depth check ---
        if self.frames.len() >= MAX_CALL_DEPTH {
            return Err(RuntimeError {
                message: format!(
                    "récursion trop profonde (limite : {} appels)",
                    MAX_CALL_DEPTH
                ),
                line,
                column,
            });
        }

        // --- 3. Build the frame ---
        let mut frame = Frame {
            vars: HashMap::new(),
            types: HashMap::new(),
            consts: std::collections::HashSet::new(),
        };

        // --- 3a. Bind parameters ---
        for (param, binding) in func.params.iter().zip(bindings.iter()) {
            let resolved = self.resolve_var_type_ref(&param.ty, param.line, param.column)?;
            if let VarType::FixedString(n) = &resolved {
                if let Value::Str(s) = &binding.value {
                    if s.chars().count() > *n {
                        return Err(RuntimeError {
                            message: format!(
                                "argument `{}` : chaîne trop longue ({} caractères pour capacité {})",
                                param.name,
                                s.chars().count(),
                                n
                            ),
                            line,
                            column,
                        });
                    }
                }
            }
            frame.vars.insert(param.name.clone(), binding.value.clone());
            frame.types.insert(param.name.clone(), resolved);
        }

        // --- 3b. Bind function-local constants  (AFTER frame exists!) ---
        for c in &func.constants {
            let ty = self.resolve_const_type(&c.ty, c.line, c.column)?;
            let v = Self::const_literal_to_value(&c.value, ty);
            frame.vars.insert(c.name.clone(), v);
            frame.types.insert(c.name.clone(), VarType::Scalar(ty));
            frame.consts.insert(c.name.clone());
        }

        // --- 3c. Bind locals ---
        for decl in &func.variables {
            let resolved = self.resolve_var_type_ref(&decl.ty, decl.line, decl.column)?;
            for vname in &decl.names {
                // let v = match &resolved {
                //     VarType::Scalar(t) => Value::default_for(*t),
                //     VarType::Array { element, bounds } => {
                //         Value::Array(ArrayValue::new(*element, bounds.clone()))
                //     }
                //     VarType::Record(_) => default_for_var_type(&decl.ty),
                //     VarType::FixedString(_) => Value::Str(String::new()),
                // };
                let v = default_for_var_type(&resolved);
                frame.vars.insert(vname.clone(), v);
                frame.types.insert(vname.clone(), resolved.clone());
            }
        }

        // --- 4. Push, execute, pop ---
        self.frames.push(frame);
        let result = self.exec_block(&func.body);

        // Capture writeback values from the frame before popping
        let writebacks: Vec<Option<Value>> = if result.is_ok() {
            func.params
                .iter()
                .zip(&bindings)
                .map(|(p, b)| {
                    b.writeback.as_ref().map(|_| {
                        self.frames
                            .last()
                            .and_then(|f| f.vars.get(&p.name).cloned())
                            .unwrap_or(Value::Int(0))
                    })
                })
                .collect()
        } else {
            vec![None; bindings.len()]
        };

        self.frames.pop();
        let flow = result?;

        // --- 5. Writeback VAR parameters ---
        for (binding, new_val)  in bindings.iter().zip(writebacks) {
            if let (Some(lv), Some(v)) = (&binding.writeback, new_val) {
                self.write_lvalue(lv, v, true)?;
            }
        }

        // --- 6. Return ---
        let fallback = self.default_return_value(&func.return_type);
        Ok(match flow {
            Flow::Return(v) => v,
            Flow::Normal => fallback,
        })
    }


    fn eval_indices(&mut self, indices: &[Expr]) -> Result<Vec<i64>, RuntimeError> {
        indices.iter().map(|e| self.eval_int(e)).collect()
    }


        fn get_var(&self, name: &str) -> Option<&Value> {
        for frame in self.frames.iter().rev() {
            if let Some(v) = frame.vars.get(name) {
                return Some(v);
            }
        }
        self.globals.get(name)
    }

    fn get_var_mut(&mut self, name: &str) -> Option<&mut Value> {
        for i in (0..self.frames.len()).rev() {
            if self.frames[i].vars.contains_key(name) {
                return self.frames[i].vars.get_mut(name);
            }
        }
        self.globals.get_mut(name)
    }

    fn get_type(&self, name: &str) -> Option<&VarType> {
        for frame in self.frames.iter().rev() {
            if let Some(t) = frame.types.get(name) {
                return Some(t);
            }
        }
        self.globals_types.get(name)
    }

    fn set_var(&mut self, name: &str, value: Value) -> Result<(), RuntimeError> {
        for frame in self.frames.iter_mut().rev() {
            if frame.vars.contains_key(name) {
                if frame.consts.contains(name) {
                    return Err(RuntimeError {
                        message: format!("`{}` est une constante", name),
                        line: 0,
                        column: 0,
                    });
                }
                frame.vars.insert(name.to_string(), value);
                return Ok(());
            }
        }
        if self.global_consts.contains(name) {
            return Err(RuntimeError {
                message: format!("`{}` est une constante", name),
                line: 0,
                column: 0,
            });
        }
        self.globals.insert(name.to_string(), value);
        Ok(())
    }

    fn resolve_var_type_ref(
        &self,
        ty: &VarTypeRef,
        line: usize,
        column: usize,
    ) -> Result<VarType, RuntimeError> {
        match ty {
            VarTypeRef::FixedString(n) => Ok(VarType::FixedString(*n)),
            VarTypeRef::Scalar(TypeRef::Builtin(t)) => Ok(VarType::Scalar(*t)),
            VarTypeRef::Scalar(TypeRef::Named(n)) => self
                .type_aliases
                .get(n)
                .cloned()
                .ok_or_else(|| RuntimeError {
                    message: format!("type `{}` non déclaré", n),
                    line,
                    column,
                }),
            VarTypeRef::Array { element, bounds } => {
                let elem: VarType = match element {
                    TypeRef::Builtin(t) =>  VarType::Scalar(*t),
                    TypeRef::Named(n) => match self.type_aliases.get(n).cloned() {
                        Some(vt) => vt,
                        None => {
                            return Err(RuntimeError {
                                message: format!("type `{}` non déclaré", n),
                                line,
                                column,
                            });
                        }
                    },
                };
                Ok(VarType::Array {
                    element: Box::new(elem),
                    bounds: bounds.clone(),
                })
            }
            VarTypeRef::Record(def) => {
                let mut fields: Vec<(String, VarType)> = Vec::new();
                for field in &def.fields {
                    match &field.ty {
                        VarTypeRef::Array { .. } => {
                            return Err(RuntimeError {
                                message: format!("le champ `{}` ne peut pas être un tableau", field.name),
                                line: field.line,
                                column: field.column,
                            });
                        }
                        VarTypeRef::Record(_) => {
                            return Err(RuntimeError {
                                message: format!(
                                    "les enregistrements imbriqués ne sont pas supportés (champ `{}`)",
                                    field.name
                                ),
                                line: field.line,
                                column: field.column,
                            });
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
                                    return Err(RuntimeError {
                                        message: format!(
                                            "le champ `{}` ne peut pas être un enregistrement",
                                            field.name
                                        ),
                                        line: field.line, column: field.column,
                                    });
                                }
                                Some(VarType::Array { .. }) => {
                                    return Err(RuntimeError {
                                        message: format!(
                                            "le champ `{}` ne peut pas être un tableau (via alias `{}`)",
                                            field.name, n
                                        ),
                                        line: field.line, column: field.column,
                                    });
                                }
                                Some(vt) => fields.push((field.name.clone(), vt)),
                                None => {
                                    return Err(RuntimeError {
                                        message: format!("type `{}` non déclaré", n),
                                        line: field.line, column: field.column,
                                    });
                                }
                            }
                        }
                    }
                }
                Ok(VarType::Record(RecordType { fields }))
            }
        }
    }


    fn default_return_value(&self, rt: &Option<TypeRef>) -> Value {
        match rt {
            None => Value::Bool(false),
            Some(TypeRef::Builtin(t)) => Value::default_for(*t),
            Some(TypeRef::Named(n)) => match self.type_aliases.get(n) {
                Some(VarType::Scalar(t)) => Value::default_for(*t),
                // Checker already rejects array return types, so this branch
                // is unreachable in valid programs.
                _ => Value::Int(0),
            },
        }
    }



    fn const_literal_to_value(v: &ConstLiteral, target: Type) -> Value {
        match (v, target) {
            (ConstLiteral::Int(n), Type::Reel) => Value::Real(*n as f64),
            (ConstLiteral::Int(n), _) => Value::Int(*n),
            (ConstLiteral::Real(x), _) => Value::Real(*x),
            (ConstLiteral::Str(s), _) => Value::Str(s.clone()),
            (ConstLiteral::Bool(b), _) => Value::Bool(*b),
        }
    }

    fn resolve_const_type(
        &self,
        ty: &TypeRef,
        line: usize,
        column: usize,
    ) -> Result<Type, RuntimeError> {
        match ty {
            TypeRef::Builtin(t) => Ok(*t),
            TypeRef::Named(n) => match self.type_aliases.get(n) {
                Some(VarType::Scalar(t)) => Ok(*t),
                Some(VarType::Array { .. }) => Err(RuntimeError {
                    message: "le type d'une constante ne peut pas être un tableau".to_string(),
                    line,
                    column,
                }),
                Some(VarType::Record(_)) => Err(RuntimeError {
                    message: "le type d'une constante ne peut pas être un enregistrement".to_string(),
                    line,
                    column,
                }),
                Some(VarType::FixedString(_)) => Ok(Type::Chaine),
                None => Err(RuntimeError {
                    message: format!("type `{}` non déclaré", n),
                    line,
                    column,
                }),
            },
        }
    }


    fn resolve_field_type(
        &mut self,
        base: &Expr,
        field: &str,
        line: usize,
        column: usize,
    ) -> Result<VarType, RuntimeError> {
        let base_val = self.eval_expr(base)?;
        match base_val {
            Value::Record(rv) => {
                let val = rv
                    .fields
                    .iter()
                    .find(|(n, _)| n == field)
                    .map(|(_, v)| v.clone())
                    .ok_or_else(|| RuntimeError {
                        message: format!("champ `{}` introuvable", field),
                        line,
                        column,
                    })?;
                Ok(match val {
                    Value::Int(_) => VarType::Scalar(Type::Entier),
                    Value::Real(_) => VarType::Scalar(Type::Reel),
                    Value::Str(_) => VarType::Scalar(Type::Chaine),
                    Value::Bool(_) => VarType::Scalar(Type::Booleen),
                    _ => VarType::Record(RecordType { fields: Vec::new() }),
                })
            }
            _ => Err(RuntimeError {
                message: "accès à un champ sur une valeur non-enregistrement".to_string(),
                line,
                column,
            }),
        }
    }

    pub fn declare_var(&mut self, name: &str, ty: VarType) {
        // let v = match &ty {
        //     VarType::Scalar(t) => Value::default_for(*t),
        //     VarType::Array { element, bounds } => {
        //         Value::Array(ArrayValue::new(*element, bounds.clone()))
        //     }
        //     VarType::FixedString(_) => Value::Str(String::new()),
        // };
        let v = default_for_var_type(&ty);
        self.globals.insert(name.to_string(), v);
        self.globals_types.insert(name.to_string(), ty);
    }

    pub fn execute_statement(&mut self, stmt: &Stmt) -> Result<(), RuntimeError> {
        match self.exec_stmt(stmt)? {
            Flow::Normal => Ok(()),
            Flow::Return(_) => Err(RuntimeError {
                message: "`Retourner` en dehors d'une fonction".to_string(),
                line: 0,
                column: 0,
            }),
        }
    }

    pub fn evaluate_expr(&mut self, expr: &Expr) -> Result<Value, RuntimeError> {
        self.eval_expr(expr)
    }

    pub fn reset(&mut self) {
        self.globals.clear();
        self.globals_types.clear();
        self.global_consts.clear();
        self.type_aliases.clear();
        self.functions.clear();
        self.frames.clear();
    }

    pub fn register_function(&mut self, func: Function) {
        self.functions.insert(func.name.clone(), func);
    }

    pub fn globals_snapshot(&self) -> Vec<(String, VarType, Value)> {
        let mut result: Vec<_> = self
            .globals
            .iter()
            .filter_map(|(name, val)| {
                self.globals_types
                    .get(name)
                    .map(|ty| (name.clone(), ty.clone(), val.clone()))
            })
            .collect();
        result.sort_by(|a, b| a.0.cmp(&b.0));
        result
    }

    pub fn resolve_repl_type(
        &self,
        ty: &VarTypeRef,
        line: usize,
        column: usize,
    ) -> Result<VarType, RuntimeError> {
        self.resolve_var_type_ref(ty, line, column)
    }

    fn capture_lvalue(
        &mut self,
        expr: &Expr,
        line: usize,
        column: usize,
    ) -> Result<LValue, RuntimeError> {
        match expr {
            Expr::Ident { name, .. } => Ok(LValue::Var(name.clone())),
            Expr::Index { name, indices, .. } => {
                let idx_vals = self.eval_indices(indices)?;
                Ok(LValue::Index { name: name.clone(), indices: idx_vals })
            }
            Expr::Field { base, field, .. } => {
                let base_lv = self.capture_lvalue(base, line, column)?;
                Ok(LValue::Field { base: Box::new(base_lv), field: field.clone() })
            }
            _ => Err(RuntimeError {
                message: "argument VAR : variable, élément ou champ attendu".to_string(),
                line,
                column,
            }),
        }
    }

    fn read_lvalue(&mut self, lv: &LValue, line: usize, column: usize) -> Result<Value, RuntimeError> {
        match lv {
            LValue::Var(name) => self.get_var(name).cloned().ok_or_else(|| RuntimeError {
                message: format!("variable `{}` non déclarée", name),
                line, column,
            }),
            LValue::Index { name, indices } => {
                let var = self.get_var(name).cloned().ok_or_else(|| RuntimeError {
                    message: format!("variable `{}` non déclarée", name),
                    line, column,
                })?;
                match var {
                    Value::Array(a) => {
                        let flat = a.flat_index(indices).map_err(|msg| RuntimeError {
                            message: format!("`{}` : {}", name, msg),
                            line, column,
                        })?;
                        Ok(a.data[flat].clone())
                    }
                    _ => Err(RuntimeError {
                        message: format!("`{}` n'est pas un tableau", name),
                        line, column,
                    }),
                }
            }
            LValue::Field { base, field } => {
                let base_val = self.read_lvalue(base, line, column)?;
                match base_val {
                    Value::Record(rv) => rv
                        .fields
                        .iter()
                        .find(|(n, _)| n == field)
                        .map(|(_, v)| v.clone())
                        .ok_or_else(|| RuntimeError {
                            message: format!("champ `{}` introuvable", field),
                            line, column,
                        }),
                    _ => Err(RuntimeError {
                        message: "accès à un champ sur une valeur non-enregistrement".to_string(),
                        line, column,
                    }),
                }
            }
        }
    }

    fn write_lvalue(
        &mut self,
        lv: &LValue,
        value: Value,
        allow_whole_compound: bool,
    ) -> Result<(), RuntimeError> {
        match lv {
            LValue::Var(name) => {
                let ty = self.get_type(name).cloned().ok_or_else(|| RuntimeError {
                    message: format!("variable `{}` non déclarée", name),
                    line: 0,
                    column: 0,
                })?;
                match ty {
                    VarType::Scalar(t) => self.set_var(name, coerce_assign(value, t)),
                    VarType::FixedString(n) => {
                        if let Value::Str(s) = &value {
                            if s.chars().count() > n {
                                return Err(RuntimeError {
                                    message: format!(
                                        "chaîne trop longue pour `{}` : {} caractères, capacité {}",
                                        name,
                                        s.chars().count(),
                                        n
                                    ),
                                    line: 0,
                                    column: 0,
                                });
                            }
                        }
                        self.set_var(name, value)
                    }
                    VarType::Record(_) if allow_whole_compound => self.set_var(name, value),
                    VarType::Record(_) => Err(RuntimeError {
                        message:
                            "affectation d'un enregistrement entier non supportée ; affectez champ par champ"
                                .to_string(),
                        line: 0,
                        column: 0,
                    }),
                    VarType::Array { .. } if allow_whole_compound => self.set_var(name, value),
                    VarType::Array { .. } => Err(RuntimeError {
                        message: "affectation de tableau entier non supportée".to_string(),
                        line: 0,
                        column: 0,
                    }),
                }
            }
            LValue::Index { name, indices } => {
                let arr_opt = match self.get_var_mut(name) {
                    Some(Value::Array(a)) => Some(a),
                    _ => None,
                };
                if let Some(a) = arr_opt {
                    let flat = a.flat_index(indices).map_err(|msg| RuntimeError {
                        message: format!("`{}` : {}", name, msg),
                        line: 0,
                        column: 0,
                    })?;
                    a.data[flat] = value;
                    return Ok(());
                }
                // String char write
                let s = match self.get_var_mut(name) {
                    Some(Value::Str(s)) => s,
                    _ => {
                        return Err(RuntimeError {
                            message: format!("`{}` n'est pas indexable", name),
                            line: 0,
                            column: 0,
                        });
                    }
                };
                let new_char = match &value {
                    Value::Str(vs) if vs.chars().count() == 1 => vs.chars().next().unwrap(),
                    _ => {
                        return Err(RuntimeError {
                            message: format!("affectation à un caractère de `{}` : longueur 1 attendue", name),
                            line: 0,
                            column: 0,
                        });
                    }
                };
                let i = indices.first().copied().unwrap_or(0);
                let mut chars: Vec<char> = s.chars().collect();
                if i < 1 || (i as usize) > chars.len() {
                    return Err(RuntimeError {
                        message: format!(
                            "indice {} hors bornes pour la chaîne `{}` (longueur {})",
                            i, name, chars.len()
                        ),
                        line: 0,
                        column: 0,
                    });
                }
                chars[(i - 1) as usize] = new_char;
                *s = chars.into_iter().collect();
                Ok(())
            }
            LValue::Field { base, field } => match base.as_ref() {
                LValue::Var(name) => {
                    let var = self.get_var_mut(name).ok_or_else(|| RuntimeError {
                        message: format!("variable `{}` non déclarée", name),
                        line: 0,
                        column: 0,
                    })?;
                    match var {
                        Value::Record(rv) => {
                            let entry = rv
                                .fields
                                .iter_mut()
                                .find(|(n, _)| n == field)
                                .ok_or_else(|| RuntimeError {
                                    message: format!("champ `{}` introuvable", field),
                                    line: 0,
                                    column: 0,
                                })?;
                            entry.1 = value;
                            Ok(())
                        }
                        _ => Err(RuntimeError {
                            message: format!("`{}` n'est pas un enregistrement", name),
                            line: 0,
                            column: 0,
                        }),
                    }
                }
                LValue::Index { name, indices } => {
                    let arr = match self.get_var_mut(name) {
                        Some(Value::Array(a)) => a,
                        _ => {
                            return Err(RuntimeError {
                                message: format!("`{}` n'est pas un tableau", name),
                                line: 0,
                                column: 0,
                            });
                        }
                    };
                    let flat = arr.flat_index(indices).map_err(|msg| RuntimeError {
                        message: format!("`{}` : {}", name, msg),
                        line: 0,
                        column: 0,
                    })?;
                    match &mut arr.data[flat] {
                        Value::Record(rv) => {
                            let entry = rv
                                .fields
                                .iter_mut()
                                .find(|(n, _)| n == field)
                                .ok_or_else(|| RuntimeError {
                                    message: format!("champ `{}` introuvable", field),
                                    line: 0,
                                    column: 0,
                                })?;
                            entry.1 = value;
                            Ok(())
                        }
                        _ => Err(RuntimeError {
                            message: format!(
                                "`{}[{}]` n'est pas un enregistrement",
                                name,
                                indices.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")
                            ),
                            line: 0,
                            column: 0,
                        }),
                    }
                }
                LValue::Field { .. } => Err(RuntimeError {
                    message: "enregistrement imbriqué : accès VAR non supporté".to_string(),
                    line: 0,
                    column: 0,
                }),
            },
        }
    }

}

// ----- Free helpers -----

fn as_real(v: &Value) -> f64 {
    match v {
        Value::Int(n) => *n as f64,
        Value::Real(x) => *x,
        _ => 0.0, // checker guarantees this branch is unreachable
    }
}

fn as_int(v: &Value) -> i64 {
    match v {
        Value::Int(n) => *n,
        _ => 0, // checker guarantees this branch is unreachable
    }
}

fn num_op<FI, FR>(
    lv: Value,
    rv: Value,
    int_op: FI,
    real_op: FR,
) -> Result<Value, RuntimeError>
where
    FI: Fn(i64, i64) -> i64,
    FR: Fn(f64, f64) -> f64,
{
    match (&lv, &rv) {
        (Value::Int(a), Value::Int(b)) => Ok(Value::Int(int_op(*a, *b))),
        _ => Ok(Value::Real(real_op(as_real(&lv), as_real(&rv)))),
    }
}

fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Real(x), Value::Real(y)) => x == y,
        (Value::Int(x), Value::Real(y)) | (Value::Real(y), Value::Int(x)) => {
            (*x as f64) == *y
        }
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        _ => false,
    }
}

fn coerce_assign(v: Value, ty: Type) -> Value {
    match (v, ty) {
        // Widening: Entier → Réel on assignment.
        (Value::Int(n), Type::Reel) => Value::Real(n as f64),
        (v, _) => v,
    }
}


fn parse_input(s: &str, ty: Type) -> Option<Value> {
    let s = s.trim();
    match ty {
        Type::Entier => s.parse::<i64>().ok().map(Value::Int),
        Type::Reel => s.parse::<f64>().ok().map(Value::Real),
        Type::Chaine => Some(Value::Str(s.to_string())),
        Type::Booleen => match s.to_lowercase().as_str() {
            "vrai" | "true" | "1" => Some(Value::Bool(true)),
            "faux" | "false" | "0" => Some(Value::Bool(false)),
            _ => None,
        },
    }
}

fn div_zero(line: usize, column: usize) -> RuntimeError {
    RuntimeError {
        message: "division par zéro".to_string(),
        line,
        column,
    }
}

fn io_err(e: io::Error) -> RuntimeError {
    RuntimeError {
        message: format!("erreur d'écriture : {}", e),
        line: 0,
        column: 0,
    }
}


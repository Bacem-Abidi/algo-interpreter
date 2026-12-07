#[derive(Debug, Clone)]
pub struct Program {
    pub functions: Vec<Function>,
    pub algorithm: Option<Algorithm>,
}

#[derive(Debug, Clone)]
pub struct Algorithm {
    pub name: Option<String>,
    pub constants: Vec<ConstDecl>,
    pub types: Vec<TypeAlias>,
    pub variables: Vec<VarDecl>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    /// `Some(t)` = Fonction returning `t`; `None` = Procédure.
    pub return_type: Option<TypeRef>,
    pub constants: Vec<ConstDecl>,
    pub types: Vec<TypeAlias>,
    pub variables: Vec<VarDecl>,
    pub body: Vec<Stmt>,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub ty: VarTypeRef,
    pub is_var: bool,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone)]
pub struct VarDecl {
    pub names: Vec<String>,
    pub ty: VarTypeRef,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Type {
    Entier,
    Reel,
    Chaine,
    Booleen,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeRef {
    Builtin(Type),
    Named(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum VarType {
    Scalar(Type),
    Array { element: Box<VarType>, bounds: Vec<(i64, i64)> },
    FixedString(usize),
    Record(RecordType),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordType {
    pub fields: Vec<(String, VarType)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VarTypeRef {
    Scalar(TypeRef),
    Array { element: TypeRef, bounds: Vec<(i64, i64)> },
    FixedString(usize),
    Record(RecordDef),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordDef {
    pub fields: Vec<FieldDef>,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldDef {
    pub name: String,
    pub ty: VarTypeRef,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone)]
pub struct TypeAlias {
    pub name: String,
    pub ty: VarTypeRef,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone)]
pub enum ConstLiteral {
    Int(i64),
    Real(f64),
    Str(String),
    Bool(bool),
}

#[derive(Debug, Clone)]
pub struct ConstDecl {
    pub name: String,
    pub ty: TypeRef,
    pub value: ConstLiteral,
    pub line: usize,
    pub column: usize,
}

impl VarType {
    pub fn element_type(&self) -> Type {
        match self {
            VarType::Scalar(t) => *t,
            VarType::Array { element, .. } => element.element_type(),
            VarType::FixedString(_) => Type::Chaine,
            VarType::Record(_) => Type::Chaine, // not really meaningful; error paths use this
        }
    }

    pub fn is_array(&self) -> bool {
        matches!(self, VarType::Array { .. })
    }

    pub fn name(&self) -> String {
        match self {
            VarType::Scalar(t) => t.name().to_string(),
            VarType::Array { element, bounds } => {
                let dims: Vec<String> = bounds
                    .iter()
                    .map(|(lo, hi)| format!("{}..{}", lo, hi))
                    .collect();
                format!("Tableau[{}] de {}", dims.join(", "), element.name())
            }
            VarType::FixedString(n) => format!("Chaîne[{}]", n),
            VarType::Record(rt) => {
                let fs: Vec<String> = rt.fields.iter()
                    .map(|(n, t)| format!("{} : {}", n, t.name()))
                    .collect();
                format!("Enregistrement({})", fs.join("; "))
            }
        }
    }
}

/// What an assignment or `Lire` can target: a plain variable or an
/// indexed element of an array.
#[derive(Debug, Clone)]
pub enum AssignTarget {
    Var(String),
    Index { name: String, indices: Vec<Expr> },
    Field { base: Box<Expr>, field: String },
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Assign {
        target: AssignTarget,
        value: Expr,
        line: usize,
        column: usize,
    },
    If {
        condition: Expr,
        then_block: Vec<Stmt>,
        else_block: Option<Vec<Stmt>>,
        line: usize,
        column: usize,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
        line: usize,
        column: usize,
    },
    For {
        var: String,
        start: Expr,
        end: Expr,
        body: Vec<Stmt>,
        line: usize,
        column: usize,
    },
    Repeat {
        body: Vec<Stmt>,
        condition: Expr,
        line: usize,
        column: usize,
    },
    Write {
        args: Vec<Expr>,
        line: usize,
        column: usize,
    },
    Read {
        targets: Vec<AssignTarget>,
        line: usize,
        column: usize,
    },
    Selon {
        expr: Expr,
        cases: Vec<CaseBranch>,
        otherwise: Option<Vec<Stmt>>,
        line: usize,
        column: usize,
    },
    Return {
        value: Option<Expr>,
        line: usize,
        column: usize,
    },
    CallStmt {
        name: String,
        args: Vec<Expr>,
        line: usize,
        column: usize,
    },
}

#[derive(Debug, Clone)]
pub struct CaseBranch {
    pub values: Vec<CaseValue>,
    pub body: Vec<Stmt>,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone)]
pub enum CaseValue {
    Int(i64),
    Real(f64),
    Str(String),
    Bool(bool),
}

impl CaseValue {
    pub fn to_value(&self) -> crate::value::Value {
        use crate::value::Value;
        match self {
            CaseValue::Int(n) => Value::Int(*n),
            CaseValue::Real(x) => Value::Real(*x),
            CaseValue::Str(s) => Value::Str(s.clone()),
            CaseValue::Bool(b) => Value::Bool(*b),
        }
    }
}


#[derive(Debug, Clone)]
pub enum Expr {
    Integer(i64),
    Real(f64),
    Str(String),
    Bool(bool),
    Ident {
        name: String,
        line: usize,
        column: usize,
    },
    Index {
        name: String,
        indices: Vec<Expr>,
        line: usize,
        column: usize,
    },
    Field {
        base: Box<Expr>,
        field: String,
        line: usize,
        column: usize,
    },
    Call {
        name: String,
        args: Vec<Expr>,
        line: usize,
        column: usize,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
        line: usize,
        column: usize,
    },
    Unary {
        op: UnOp,
        operand: Box<Expr>,
        line: usize,
        column: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    IntDiv,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnOp {
    Neg,
    Not,
}

impl Type {
    pub fn name(&self) -> &'static str {
        match self {
            Type::Entier => "Entier",
            Type::Reel => "Réel",
            Type::Chaine => "Chaîne",
            Type::Booleen => "Booléen",
        }
    }
}

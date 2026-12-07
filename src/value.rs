use crate::ast::Type;
use crate::ast::VarType;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i64),
    Real(f64),
    Str(String),
    Bool(bool),
    Array(ArrayValue),
    Record(RecordValue),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordValue {
    pub fields: Vec<(String, Value)>,
}

impl Value {
    /// The zero-value for a declared type. Matches Tunisian Algo convention
    /// (variables are initialized when declared).
    pub fn default_for(ty: Type) -> Self {
        match ty {
            Type::Entier => Value::Int(0),
            Type::Reel => Value::Real(0.0),
            Type::Chaine => Value::Str(String::new()),
            Type::Booleen => Value::Bool(false),
        }
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Int(n) => write!(f, "{}", n),
            Value::Real(x) => write!(f, "{}", format_real(*x)),
            Value::Str(s) => write!(f, "{}", s),
            Value::Bool(b) => write!(f, "{}", if *b { "vrai" } else { "faux" }),
            Value::Array(_) => write!(f, "<tableau>"),
            Value::Record(rv) => {
                write!(f, "{{ ")?;
                for (i, (name, val)) in rv.fields.iter().enumerate() {
                    if i > 0 { write!(f, ", ")?; }
                    write!(f, "{} = {}", name, val)?;
                }
                write!(f, " }}")
            }
        }
    }
}

pub(crate) fn format_real(x: f64) -> String {
    if !x.is_finite() {
        return format!("{}", x);
    }
    // Round to 6 decimal places, then trim noise.
    let rounded = (x * 1e6).round() / 1e6;
    if rounded.fract() == 0.0 && rounded.abs() < 1e15 {
        return format!("{:.1}", rounded);
    }
    let s = format!("{:.6}", rounded);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrayValue {
    pub element: Box<VarType>,
    pub bounds: Vec<(i64, i64)>,
    /// Flattened row-major storage. Length = product of dimensions.
    pub data: Vec<Value>,
}


impl ArrayValue {
    pub fn new(element: Box<VarType>, bounds: Vec<(i64, i64)>) -> Self {
        let total: usize = bounds
            .iter()
            .map(|(lo, hi)| (hi - lo + 1).max(0) as usize)
            .product();
        let data = (0..total)
            .map(|_| default_for_var_type(&element))
            .collect();
        Self { element, bounds, data }
    }

    pub fn flat_index(&self, indices: &[i64]) -> Result<usize, String> {
        debug_assert_eq!(indices.len(), self.bounds.len());
        let mut flat: usize = 0;
        for (d, (idx, (lo, hi))) in indices.iter().zip(&self.bounds).enumerate() {
            if *idx < *lo || *idx > *hi {
                return Err(format!(
                    "indice {} hors bornes pour la dimension {} : bornes [{}, {}]",
                    idx, d + 1, lo, hi
                ));
            }
            let size = (hi - lo + 1) as usize;
            flat = flat * size + (*idx - lo) as usize;
        }
        Ok(flat)
    }
}

pub fn default_for_var_type(ty: &VarType) -> Value {
    match ty {
        VarType::Scalar(t) => Value::default_for(*t),
        VarType::FixedString(_) => Value::Str(String::new()),
        VarType::Record(rt) => {
            Value::Record(RecordValue {
                fields: rt
                    .fields
                    .iter()
                    .map(|(n, t)| (n.clone(), default_for_var_type(t)))
                    .collect(),
            })
        }
        VarType::Array { element, bounds } => {
            Value::Array(ArrayValue::new(element.clone(), bounds.clone()))
        }
    }
}

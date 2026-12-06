use crate::ast::Type;
use crate::value::{format_real, Value};

#[derive(Debug, Clone, Copy)]
pub enum ArgKind {
    Num,
    Int,
    Str,
    Bool,
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RetType {
    None,
    Fixed(Type),
    /// Entier if all numeric args are Entier, Réel otherwise.
    Numeric,
}

#[derive(Debug)]
pub struct BuiltinSig {
    pub min_args: usize,
    pub max_args: usize,
    pub arg_kinds: &'static [ArgKind],
    pub ret: RetType,
    /// Index of the argument that must be a variable and is mutated (procedures only).
    pub mutated_arg: Option<usize>,
}

fn normalize(name: &str) -> String {
    name.to_lowercase()
        .replace('é', "e").replace('è', "e").replace('ê', "e").replace('ë', "e")
        .replace('à', "a").replace('â', "a").replace('ä', "a")
        .replace('î', "i").replace('ï', "i")
        .replace('ô', "o").replace('ö', "o")
        .replace('ù', "u").replace('û', "u").replace('ü', "u")
        .replace('ç', "c")
        .replace('_', "")
        .replace('-', "")
}

pub fn lookup(name: &str) -> Option<BuiltinSig> {
    let n = normalize(name);
    Some(match n.as_str() {
        // === Numeric functions ===
        "abs" => BuiltinSig {
            min_args: 1, max_args: 1,
            arg_kinds: &[ArgKind::Num],
            ret: RetType::Numeric,
            mutated_arg: None,
        },
        "racine" => BuiltinSig {
            min_args: 1, max_args: 1,
            arg_kinds: &[ArgKind::Num],
            ret: RetType::Fixed(Type::Reel),
            mutated_arg: None,
        },
        "carre" => BuiltinSig {
            min_args: 1, max_args: 1,
            arg_kinds: &[ArgKind::Num],
            ret: RetType::Numeric,
            mutated_arg: None,
        },
        "arrondi" => BuiltinSig {
            min_args: 1, max_args: 1,
            arg_kinds: &[ArgKind::Num],
            ret: RetType::Fixed(Type::Entier),
            mutated_arg: None,
        },
        "ent" | "tronc" => BuiltinSig {
            min_args: 1, max_args: 1,
            arg_kinds: &[ArgKind::Num],
            ret: RetType::Fixed(Type::Entier),
            mutated_arg: None,
        },
        "puissance" => BuiltinSig {
            min_args: 2, max_args: 2,
            arg_kinds: &[ArgKind::Num, ArgKind::Num],
            ret: RetType::Fixed(Type::Reel),
            mutated_arg: None,
        },
        "aleatoire" => BuiltinSig {
            min_args: 1, max_args: 1,
            arg_kinds: &[ArgKind::Int],
            ret: RetType::Fixed(Type::Entier),
            mutated_arg: None,
        },

        // === String functions ===
        "longueur" => BuiltinSig {
            min_args: 1, max_args: 1,
            arg_kinds: &[ArgKind::Str],
            ret: RetType::Fixed(Type::Entier),
            mutated_arg: None,
        },
        "trouve" => BuiltinSig {
            min_args: 2, max_args: 2,
            arg_kinds: &[ArgKind::Str, ArgKind::Str],
            ret: RetType::Fixed(Type::Entier),
            mutated_arg: None,
        },
        "majuscule" => BuiltinSig {
            min_args: 1, max_args: 1,
            arg_kinds: &[ArgKind::Str],
            ret: RetType::Fixed(Type::Chaine),
            mutated_arg: None,
        },
        "minuscule" => BuiltinSig {
            min_args: 1, max_args: 1,
            arg_kinds: &[ArgKind::Str],
            ret: RetType::Fixed(Type::Chaine),
            mutated_arg: None,
        },
        "valeur" => BuiltinSig {
            min_args: 1, max_args: 1,
            arg_kinds: &[ArgKind::Str],
            ret: RetType::Fixed(Type::Entier),
            mutated_arg: None,
        },
        "convch" => BuiltinSig {
            min_args: 1, max_args: 1,
            arg_kinds: &[ArgKind::Num],
            ret: RetType::Fixed(Type::Chaine),
            mutated_arg: None,
        },

        // === String procedures ===
        "concatener" => BuiltinSig {
            min_args: 2, max_args: 2,
            arg_kinds: &[ArgKind::Str, ArgKind::Str],
            ret: RetType::None,
            mutated_arg: Some(0),
        },
        "souschaine" => BuiltinSig {
            min_args: 3, max_args: 4,
            arg_kinds: &[ArgKind::Str, ArgKind::Str, ArgKind::Int, ArgKind::Int],
            ret: RetType::None,
            mutated_arg: Some(1),
        },

        _ => return None,
    })
}

// ---------- Execution ----------

use crate::interpreter::RuntimeError;

fn rt(msg: String, line: usize, column: usize) -> RuntimeError {
    RuntimeError { message: msg, line, column }
}

fn to_f64(v: &Value) -> Result<f64, ()> {
    match v {
        Value::Int(i) => Ok(*i as f64),
        Value::Real(r) => Ok(*r),
        _ => Err(()),
    }
}

pub fn execute_function(
    name: &str,
    args: &[Value],
    line: usize,
    column: usize,
) -> Result<Value, RuntimeError> {
    let n = normalize(name);
    match n.as_str() {
        "abs" => match &args[0] {
            Value::Int(i) => Ok(Value::Int(i.abs())),
            Value::Real(r) => Ok(Value::Real(r.abs())),
            _ => Err(rt(format!("`{}` : argument numérique attendu", name), line, column)),
        },
        "racine" => {
            let x = to_f64(&args[0])
                .map_err(|_| rt(format!("`{}` : argument numérique attendu", name), line, column))?;
            if x < 0.0 {
                return Err(rt("Racine d'un nombre négatif".to_string(), line, column));
            }
            Ok(Value::Real(x.sqrt()))
        }
        "carre" => match &args[0] {
            Value::Int(i) => Ok(Value::Int(i * i)),
            Value::Real(r) => Ok(Value::Real(r * r)),
            _ => Err(rt(format!("`{}` : argument numérique attendu", name), line, column)),
        },
        "arrondi" => match &args[0] {
            Value::Int(i) => Ok(Value::Int(*i)),
            Value::Real(r) => Ok(Value::Int(r.round() as i64)),
            _ => Err(rt(format!("`{}` : argument numérique attendu", name), line, column)),
        },
        "ent" | "tronc" => match &args[0] {
            Value::Int(i) => Ok(Value::Int(*i)),
            Value::Real(r) => Ok(Value::Int(r.trunc() as i64)),
            _ => Err(rt(format!("`{}` : argument numérique attendu", name), line, column)),
        },
        "puissance" => {
            let base = to_f64(&args[0])
                .map_err(|_| rt("Puissance : argument non numérique".to_string(), line, column))?;
            let exp = to_f64(&args[1])
                .map_err(|_| rt("Puissance : argument non numérique".to_string(), line, column))?;
            Ok(Value::Real(base.powf(exp)))
        }
        "aleatoire" => match &args[0] {
            Value::Int(n) => {
                if *n < 1 {
                    return Err(rt(
                        "Aléatoire(n) : n doit être >= 1".to_string(),
                        line,
                        column,
                    ));
                }
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(1);
                let r = ((nanos.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407)
                    >> 33) as i64 % *n) + 1;
                Ok(Value::Int(r))
            }
            _ => Err(rt("Aléatoire : argument Entier attendu".to_string(), line, column)),
        },
        "longueur" => match &args[0] {
            Value::Str(s) => Ok(Value::Int(s.chars().count() as i64)),
            _ => Err(rt("Longueur : argument Chaîne attendu".to_string(), line, column)),
        },
        "trouve" => match (&args[0], &args[1]) {
            (Value::Str(haystack), Value::Str(needle)) => {
                if needle.is_empty() {
                    return Ok(Value::Int(0));
                }
                let h: Vec<char> = haystack.chars().collect();
                let n_chars: Vec<char> = needle.chars().collect();
                if n_chars.len() > h.len() {
                    return Ok(Value::Int(0));
                }
                for i in 0..=(h.len() - n_chars.len()) {
                    if h[i..i + n_chars.len()] == n_chars[..] {
                        return Ok(Value::Int((i + 1) as i64));
                    }
                }
                Ok(Value::Int(0))
            }
            _ => Err(rt("Trouve : deux Chaînes attendues".to_string(), line, column)),
        },
        "majuscule" => match &args[0] {
            Value::Str(s) => Ok(Value::Str(s.to_uppercase())),
            _ => Err(rt("Majuscule : argument Chaîne attendu".to_string(), line, column)),
        },
        "minuscule" => match &args[0] {
            Value::Str(s) => Ok(Value::Str(s.to_lowercase())),
            _ => Err(rt("Minuscule : argument Chaîne attendu".to_string(), line, column)),
        },
        "valeur" => match &args[0] {
            Value::Str(s) => s.trim().parse::<i64>().map(Value::Int).map_err(|_| {
                rt(format!("Valeur : \"{}\" n'est pas un entier", s), line, column)
            }),
            _ => Err(rt("Valeur : argument Chaîne attendu".to_string(), line, column)),
        },
        "convch" => match &args[0] {
            Value::Int(i) => Ok(Value::Str(i.to_string())),
            Value::Real(r) => Ok(Value::Str(format_real(*r))),
            _ => Err(rt("ConvCh : argument numérique attendu".to_string(), line, column)),
        },
        _ => Err(rt(format!("fonction prédéfinie `{}` inconnue", name), line, column)),
    }
}

pub fn execute_procedure(
    name: &str,
    args: &mut [Value],
    line: usize,
    column: usize,
) -> Result<(), RuntimeError> {
    let n = normalize(name);
    match n.as_str() {
        "concatener" => match (&args[0], &args[1]) {
            (Value::Str(a), Value::Str(b)) => {
                args[0] = Value::Str(format!("{}{}", a, b));
                Ok(())
            }
            _ => Err(rt("Concaténer : deux Chaînes attendues".to_string(), line, column)),
        },
        "souschaine" => {
            let ch1 = match &args[0] {
                Value::Str(s) => s.clone(),
                _ => return Err(rt("Sous_Chaîne : chaîne source attendue".to_string(), line, column)),
            };
            let pos = match &args[2] {
                Value::Int(i) => *i,
                _ => return Err(rt("Sous_Chaîne : position Entier attendue".to_string(), line, column)),
            };
            let count: Option<i64> = if args.len() == 4 {
                match &args[3] {
                    Value::Int(i) => Some(*i),
                    _ => return Err(rt("Sous_Chaîne : N doit être un Entier".to_string(), line, column)),
                }
            } else {
                None
            };

            let chars: Vec<char> = ch1.chars().collect();
            if pos < 1 || (pos as usize) > chars.len() {
                return Err(rt(
                    format!(
                        "Sous_Chaîne : position {} hors bornes (chaîne de longueur {})",
                        pos, chars.len()
                    ),
                    line,
                    column,
                ));
            }
            let start = (pos - 1) as usize;
            let n_chars = match count {
                Some(k) if k >= 0 => k as usize,
                Some(k) => {
                    return Err(rt(
                        format!("Sous_Chaîne : N doit être >= 0, trouvé {}", k),
                        line,
                        column,
                    ));
                }
                None => chars.len() - start,
            };
            let end = (start + n_chars).min(chars.len());
            args[1] = Value::Str(chars[start..end].iter().collect());
            Ok(())
        }
        _ => Err(rt(format!("procédure prédéfinie `{}` inconnue", name), line, column)),
    }
}

pub fn kind_name(k: ArgKind) -> &'static str {
    match k {
        ArgKind::Num => "numérique",
        ArgKind::Int => "Entier",
        ArgKind::Str => "Chaîne",
        ArgKind::Bool => "Booléen",
        ArgKind::Any => "quelconque",
    }
}

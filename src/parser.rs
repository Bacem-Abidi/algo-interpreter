use crate::ast::*;
use crate::error::ParseError;
use crate::token::{Token, TokenKind};

pub enum ReplInput {
    Declaration(String, VarTypeRef),
    Stmt(Stmt),
    Expr(Expr),
}

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    pub fn parse(&mut self) -> Result<Program, ParseError> {
        self.parse_program()
    }

    // ----- Program -----

    fn parse_program(&mut self) -> Result<Program, ParseError> {
        self.skip_newlines();

        // Optional "Fonctions et Procédures" / "Procédures et Fonctions" header.
        loop {
            if self.eat(&TokenKind::Fonctions) || self.eat(&TokenKind::Procedures) {
                self.eat(&TokenKind::Et);
            } else {
                break;
            }
        }
        self.skip_newlines();

        // Functions before the algorithm
        let mut functions = Vec::new();
        while matches!(self.peek(), TokenKind::Fonction | TokenKind::Procedure) {
            functions.push(self.parse_function()?);
            self.skip_newlines();
        }

        // Optional main algorithm
        let algorithm = if self.check(&TokenKind::Algorithme)
            || self.check(&TokenKind::Variables)
            || self.check(&TokenKind::Debut)
        {
            Some(self.parse_algorithm()?)
        } else {
            None
        };
        self.skip_newlines();

        // Functions after the algorithm (uncommon but allowed)
        while matches!(self.peek(), TokenKind::Fonction | TokenKind::Procedure) {
            functions.push(self.parse_function()?);
            self.skip_newlines();
        }

        self.expect(TokenKind::Eof, "fin de fichier")?;
        Ok(Program { functions, algorithm })
    }

    fn parse_algorithm(&mut self) -> Result<Algorithm, ParseError> {
        let name = if self.eat(&TokenKind::Algorithme) {
            let (n, _) = self.expect_ident("nom d'algorithme")?;
            self.skip_newlines();
            Some(n)
        } else {
            None
        };

        let constants = if self.eat(&TokenKind::Constante) {
            self.parse_const_section()?
        } else {
            Vec::new()
        };

        let types = if self.eat(&TokenKind::Type) || self.eat(&TokenKind::Types) {
            self.parse_type_section()?
        } else {
            Vec::new()
        };

        let variables = if self.eat(&TokenKind::Variables) {
            self.skip_newlines();
            self.parse_var_decls()?
        } else {
            Vec::new()
        };

        self.expect(TokenKind::Debut, "`Début`")?;
        self.skip_newlines();
        let body = self.parse_block(&[TokenKind::Fin])?;
        self.expect(TokenKind::Fin, "`Fin`")?;
        // Optional trailing algorithm name: `FIN Circonference_Cercle`
        if matches!(self.peek(), TokenKind::Ident(_)) {
            self.advance();
        }

        Ok(Algorithm {
            name,
            constants,
            types,
            variables,
            body,
        })
    }

    fn parse_function(&mut self) -> Result<Function, ParseError> {
        let is_function = self.eat(&TokenKind::Fonction);
        if !is_function {
            self.expect(TokenKind::Procedure, "`Fonction` ou `Procédure`")?;
        }

        let (name, tok) = self.expect_ident("nom de fonction")?;
        let line = tok.line;
        let column = tok.column;

        self.expect(TokenKind::LParen, "`(`")?;
        let mut params = Vec::new();
        if !self.check(&TokenKind::RParen) {
            params.extend(self.parse_param_group()?);
            while self.eat(&TokenKind::Semicolon) {
                params.extend(self.parse_param_group()?);
            }
        }
        self.expect(TokenKind::RParen, "`)`")?;

        let return_type = if is_function {
            self.expect(TokenKind::Colon, "`:` et type de retour")?;
            Some(self.parse_type_ref()?)
        } else {
            None
        };
        self.skip_newlines();

        let constants = if self.eat(&TokenKind::Constante) {
            self.parse_const_section()?
        } else {
            Vec::new()
        };

        let types = if self.eat(&TokenKind::Type) || self.eat(&TokenKind::Types) {
            self.parse_type_section()?
        } else {
            Vec::new()
        };

        let variables = if self.eat(&TokenKind::Variables) {
            self.skip_newlines();
            self.parse_var_decls()?
        } else {
            Vec::new()
        };

        self.expect(TokenKind::Debut, "`Début`")?;
        self.skip_newlines();
        let body = self.parse_block(&[TokenKind::Fin])?;
        self.expect(TokenKind::Fin, "`Fin`")?;

        Ok(Function {
            name,
            params,
            return_type,
            constants,
            types,
            variables,
            body,
            line,
            column,
        })
    }

    fn parse_param_group(&mut self) -> Result<Vec<Param>, ParseError> {
        let is_var = self.eat(&TokenKind::Var);

        let mut names = Vec::new();
        let (first, first_tok) = self.expect_ident("nom de paramètre")?;
        names.push((first, first_tok));
        while self.eat(&TokenKind::Comma) {
            let (n, t) = self.expect_ident("nom de paramètre")?;
            names.push((n, t));
        }
        self.expect(TokenKind::Colon, "`:`")?;
        let ty = self.parse_var_type()?;

        Ok(names
            .into_iter()
            .map(|(name, tok)| Param {
                name,
                ty: ty.clone(),
                is_var,
                line: tok.line,
                column: tok.column,
            })
            .collect())
    }

    fn parse_var_decls(&mut self) -> Result<Vec<VarDecl>, ParseError> {
        let mut decls = Vec::new();
        while matches!(self.peek(), TokenKind::Ident(_))|| matches!(self.peek(), TokenKind::A) {
            let mut names = Vec::new();
            let (name, tok) = self.expect_ident("nom de variable")?;
            names.push(name);
            while self.eat(&TokenKind::Comma) {
                let (name, _) = self.expect_ident("nom de variable")?;
                names.push(name);
            }
            self.expect(TokenKind::Colon, "`:`")?;
            let ty = self.parse_var_type()?;
            decls.push(VarDecl {
                names,
                ty,
                line: tok.line,
                column: tok.column,
            });
            self.skip_newlines();
        }
        Ok(decls)
    }

    fn parse_record_def(&mut self) -> Result<RecordDef, ParseError> {
        let start = self.current().clone();
        self.skip_newlines();
        let mut fields = Vec::new();
        while matches!(self.peek(), TokenKind::Ident(_)) {
            let (name, tok) = self.expect_ident("nom de champ")?;
            self.expect(TokenKind::Colon, "`:`")?;
            let ty = self.parse_var_type()?;
            fields.push(FieldDef {
                name,
                ty,
                line: tok.line,
                column: tok.column,
            });
            self.skip_newlines();
        }
        self.expect(TokenKind::Fin, "`Fin`")?;
        self.expect(TokenKind::Enregistrement, "`Enregistrement`")?;
        Ok(RecordDef {
            fields,
            line: start.line,
            column: start.column,
        })
    }

    fn parse_type_ref(&mut self) -> Result<TypeRef, ParseError> {
        let tok = self.current().clone();
        let ty = match &tok.kind {
            TokenKind::Entier  => TypeRef::Builtin(Type::Entier),
            TokenKind::Reel    => TypeRef::Builtin(Type::Reel),
            TokenKind::Chaine  => TypeRef::Builtin(Type::Chaine),
            TokenKind::Booleen => TypeRef::Builtin(Type::Booleen),
            TokenKind::Ident(name) => TypeRef::Named(name.clone()),
            _ => return Err(ParseError::unexpected(
                &tok,
                "un type (`Entier`, `Réel`, `Chaîne`, `Booléen` ou nom de type)",
            )),
        };
        self.advance();
        Ok(ty)
    }

    fn parse_var_type(&mut self) -> Result<VarTypeRef, ParseError> {
        if self.eat(&TokenKind::Tableau) {
            self.expect(TokenKind::LBracket, "`[`")?;
            let mut bounds = Vec::new();
            loop {
                let lo = self.expect_int_literal("borne inférieure (entier)")?;
                self.expect(TokenKind::DotDot, "`..`")?;
                let hi = self.expect_int_literal("borne supérieure (entier)")?;
                bounds.push((lo, hi));
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RBracket, "`]`")?;
            self.expect(TokenKind::De, "`de`")?;
            let element = self.parse_type_ref()?;
            Ok(VarTypeRef::Array { element, bounds })
        } else if self.eat(&TokenKind::Enregistrement) {
            let def = self.parse_record_def()?;
            Ok(VarTypeRef::Record(def))
        } else {
            let scalar = self.parse_type_ref()?;
            // `Chaîne[N]` — fixed-capacity string
            if matches!(&scalar, TypeRef::Builtin(Type::Chaine))
                && self.check(&TokenKind::LBracket)
            {
                let tok = self.current().clone();
                self.advance(); // `[`
                let n = self.expect_int_literal("taille maximale (entier >= 1)")?;
                if n < 1 {
                    return Err(ParseError {
                        message: format!("taille maximale de chaîne invalide : {} (doit être >= 1)", n),
                        line: tok.line,
                        column: tok.column,
                    });
                }
                self.expect(TokenKind::RBracket, "`]`")?;
                return Ok(VarTypeRef::FixedString(n as usize));
            }
            Ok(VarTypeRef::Scalar(scalar))
        }
    }

    fn parse_type_section(&mut self) -> Result<Vec<TypeAlias>, ParseError> {
        let mut aliases = Vec::new();
        self.skip_newlines();
        while matches!(self.peek(), TokenKind::Ident(_)) {
            let (name, tok) = self.expect_ident("nom de type")?;
            self.expect(TokenKind::Equal, "`=`")?;
            let ty = self.parse_var_type()?;
            aliases.push(TypeAlias {
                name,
                ty,
                line: tok.line,
                column: tok.column,
            });
            self.skip_newlines();
        }
        Ok(aliases)
    }

    fn parse_const_section(&mut self) -> Result<Vec<ConstDecl>, ParseError> {
        let mut decls = Vec::new();
        self.skip_newlines();
        while matches!(self.peek(), TokenKind::Ident(_)) {
            let (name, tok) = self.expect_ident("nom de constante")?;
            self.expect(TokenKind::Colon, "`:`")?;
            let ty = self.parse_type_ref()?;
            self.expect(TokenKind::Equal, "`=`")?;
            let value = self.parse_const_literal()?;
            decls.push(ConstDecl {
                name,
                ty,
                value,
                line: tok.line,
                column: tok.column,
            });
            self.skip_newlines();
        }
        Ok(decls)
    }

    fn parse_const_literal(&mut self) -> Result<ConstLiteral, ParseError> {
        let neg = self.eat(&TokenKind::Minus);
        let tok = self.current().clone();
        let lit = match (&tok.kind, neg) {
            (TokenKind::Integer(n), true) => {
                let v = -*n;
                self.advance();
                ConstLiteral::Int(v)
            }
            (TokenKind::Integer(n), false) => {
                let v = *n;
                self.advance();
                ConstLiteral::Int(v)
            }
            (TokenKind::Real(x), true) => {
                let v = -*x;
                self.advance();
                ConstLiteral::Real(v)
            }
            (TokenKind::Real(x), false) => {
                let v = *x;
                self.advance();
                ConstLiteral::Real(v)
            }
            (TokenKind::Str(s), false) => {
                let v = s.clone();
                self.advance();
                ConstLiteral::Str(v)
            }
            (TokenKind::Vrai, false) => {
                self.advance();
                ConstLiteral::Bool(true)
            }
            (TokenKind::Faux, false) => {
                self.advance();
                ConstLiteral::Bool(false)
            }
            _ => return Err(ParseError::unexpected(&tok, "une valeur littérale (constante)")),
        };
        Ok(lit)
    }

    fn expect_int_literal(&mut self, what: &str) -> Result<i64, ParseError> {
        match &self.current().kind {
            TokenKind::Integer(n) => {
                let n = *n;
                self.advance();
                Ok(n)
            }
            _ => Err(ParseError::unexpected(self.current(), what)),
        }
    }

    // ----- Blocks & statements -----

    fn parse_block(&mut self, terminators: &[TokenKind]) -> Result<Vec<Stmt>, ParseError> {
        let mut stmts = Vec::new();
        self.skip_newlines();
        loop {
            if terminators.iter().any(|t| self.check(t)) {
                break;
            }
            if matches!(self.peek(), TokenKind::Eof) {
                return Err(ParseError::unexpected(
                    self.current(),
                    "une instruction ou fin de bloc",
                ));
            }
            let stmt = self.parse_stmt()?;
            stmts.push(stmt);
            self.skip_newlines();
        }
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, ParseError> {
        match self.peek() {
            TokenKind::Si        => self.parse_if(),
            TokenKind::TantQue   => self.parse_while(),
            TokenKind::Pour      => self.parse_for(),
            TokenKind::Repeter   => self.parse_repeat(),
            TokenKind::Ecrire    => self.parse_write(),
            TokenKind::Lire      => self.parse_read(),
            TokenKind::Retourner => self.parse_return(),
            TokenKind::Selon => self.parse_selon(),
            TokenKind::Ident(_) | TokenKind::A => {
                if matches!(self.peek_at(1), Some(TokenKind::LParen)) {
                    self.parse_call_stmt()
                } else {
                    self.parse_assign()
                }
            }
            _ => Err(ParseError::unexpected(self.current(), "une instruction")),
        }
    }

    fn parse_call_stmt(&mut self) -> Result<Stmt, ParseError> {
        let tok = self.current().clone();
        let name = match &tok.kind {
            TokenKind::Ident(s) => s.clone(),
            TokenKind::A => "a".to_string(),
            _ => unreachable!(),
        };
        self.advance();
        self.expect(TokenKind::LParen, "`(`")?;
        let mut args = Vec::new();
        if !self.check(&TokenKind::RParen) {
            args.push(self.parse_expr()?);
            while self.eat(&TokenKind::Comma) {
                args.push(self.parse_expr()?);
            }
        }
        self.expect(TokenKind::RParen, "`)`")?;
        Ok(Stmt::CallStmt {
            name,
            args,
            line: tok.line,
            column: tok.column,
        })
    }

    fn parse_assign(&mut self) -> Result<Stmt, ParseError> {
        let tok = self.current().clone();
        let target = self.parse_assign_target()?;
        self.expect(TokenKind::Arrow, "`<-`")?;
        let value = self.parse_expr()?;
        Ok(Stmt::Assign {
            target,
            value,
            line: tok.line,
            column: tok.column,
        })
    }

    fn parse_assign_target(&mut self) -> Result<AssignTarget, ParseError> {
        let base = self.parse_primary_base()?;
        if self.check(&TokenKind::Dot) {
            self.advance();
            let (field, _) = self.expect_ident("nom de champ")?;
            return Ok(AssignTarget::Field {
                base: Box::new(base),
                field,
            });
        }
        match base {
            Expr::Ident { name, .. } => Ok(AssignTarget::Var(name)),
            Expr::Index { name, indices, .. } => Ok(AssignTarget::Index { name, indices }),
            _ => Err(ParseError {
                message: "cible d'affectation invalide (variable ou tableau[...] attendu)".to_string(),
                line: 0,
                column: 0,
            }),
        }
    }

    fn parse_selon(&mut self) -> Result<Stmt, ParseError> {
        let tok = self.advance(); // consume `Selon`
        let expr = self.parse_expr()?;
        self.expect(TokenKind::Faire, "`Faire`")?;
        self.skip_newlines();

        let mut cases = Vec::new();
        while self.check(&TokenKind::Cas) {
            let case_tok = self.advance(); // consume `Cas`
            let mut values = vec![self.parse_case_value()?];
            while self.eat(&TokenKind::Comma) {
                values.push(self.parse_case_value()?);
            }
            self.expect(TokenKind::Colon, "`:`")?;
            self.skip_newlines();
            let body = self.parse_block(&[
                TokenKind::Cas,
                TokenKind::Sinon,
                TokenKind::FinSelon,
            ])?;
            cases.push(CaseBranch {
                values,
                body,
                line: case_tok.line,
                column: case_tok.column,
            });
            self.skip_newlines();
        }

        let otherwise = if self.eat(&TokenKind::Sinon) {
            // `Sinon` has an optional `:` — accept either form
            self.eat(&TokenKind::Colon);
            self.skip_newlines();
            Some(self.parse_block(&[TokenKind::FinSelon])?)
        } else {
            None
        };

        self.expect(TokenKind::FinSelon, "`FinSelon`")?;
        Ok(Stmt::Selon {
            expr,
            cases,
            otherwise,
            line: tok.line,
            column: tok.column,
        })
    }

    fn parse_case_value(&mut self) -> Result<CaseValue, ParseError> {
        let neg = self.eat(&TokenKind::Minus);
        let tok = self.current().clone();
        let v = match (&tok.kind, neg) {
            (TokenKind::Integer(n), false) => {
                let n = *n;
                self.advance();
                CaseValue::Int(n)
            }
            (TokenKind::Integer(n), true) => {
                let n = -*n;
                self.advance();
                CaseValue::Int(n)
            }
            (TokenKind::Real(x), false) => {
                let x = *x;
                self.advance();
                CaseValue::Real(x)
            }
            (TokenKind::Real(x), true) => {
                let x = -*x;
                self.advance();
                CaseValue::Real(x)
            }
            (TokenKind::Str(s), false) => {
                let s = s.clone();
                self.advance();
                CaseValue::Str(s)
            }
            (TokenKind::Vrai, false) => {
                self.advance();
                CaseValue::Bool(true)
            }
            (TokenKind::Faux, false) => {
                self.advance();
                CaseValue::Bool(false)
            }
            _ => {
                return Err(ParseError::unexpected(
                    &tok,
                    "une valeur littérale (entier, réel, chaîne ou booléen)",
                ))
            }
        };
        Ok(v)
    }

    fn parse_if(&mut self) -> Result<Stmt, ParseError> {
        let tok = self.advance(); // consume `Si`
        let stmt = self.parse_if_after_si(tok)?;
        self.expect(TokenKind::FinSi, "`FinSi`")?;
        Ok(stmt)
    }

    /// Parses the part of an `Si` statement after `Si` has been consumed,
    /// including any `Sinon Si` chain. Does NOT consume the trailing `FinSi` —
    /// the outermost `parse_if` does.
    fn parse_if_after_si(&mut self, tok: Token) -> Result<Stmt, ParseError> {
        let condition = self.parse_expr()?;
        self.expect(TokenKind::Alors, "`Alors`")?;
        self.skip_newlines();
        let then_block = self.parse_block(&[TokenKind::Sinon, TokenKind::FinSi])?;

        let else_block = if self.eat(&TokenKind::Sinon) {
            self.skip_newlines();
            if self.check(&TokenKind::Si) {
                // `Sinon Si` — desugar into a nested If as the sole element of else_block
                let tok2 = self.advance(); // consume `Si`
                let nested = self.parse_if_after_si(tok2)?;
                Some(vec![nested])
            } else {
                Some(self.parse_block(&[TokenKind::FinSi])?)
            }
        } else {
            None
        };

        Ok(Stmt::If {
            condition,
            then_block,
            else_block,
            line: tok.line,
            column: tok.column,
        })
    }

    fn parse_while(&mut self) -> Result<Stmt, ParseError> {
        let tok = self.advance();
        let condition = self.parse_expr()?;
        self.expect(TokenKind::Faire, "`Faire`")?;
        self.skip_newlines();
        let body = self.parse_block(&[TokenKind::FinTantQue])?;
        self.expect(TokenKind::FinTantQue, "`FinTantQue`")?;
        Ok(Stmt::While {
            condition,
            body,
            line: tok.line,
            column: tok.column,
        })
    }

    fn parse_for(&mut self) -> Result<Stmt, ParseError> {
        let tok = self.advance();
        let (var, _) = self.expect_ident("variable de boucle")?;
        self.expect(TokenKind::De, "`De`")?;
        let start = self.parse_expr()?;
        self.expect(TokenKind::A, "`À`")?;
        let end = self.parse_expr()?;
        self.expect(TokenKind::Faire, "`Faire`")?;
        self.skip_newlines();
        let body = self.parse_block(&[TokenKind::FinPour])?;
        self.expect(TokenKind::FinPour, "`FinPour`")?;
        Ok(Stmt::For {
            var,
            start,
            end,
            body,
            line: tok.line,
            column: tok.column,
        })
    }

    fn parse_repeat(&mut self) -> Result<Stmt, ParseError> {
        let tok = self.advance();
        self.skip_newlines();
        let body = self.parse_block(&[TokenKind::JusquA])?;
        self.expect(TokenKind::JusquA, "`Jusqu'à`")?;
        let condition = self.parse_expr()?;
        Ok(Stmt::Repeat {
            body,
            condition,
            line: tok.line,
            column: tok.column,
        })
    }

    fn parse_write(&mut self) -> Result<Stmt, ParseError> {
        let tok = self.advance();
        self.expect(TokenKind::LParen, "`(`")?;
        let mut args = Vec::new();
        if !self.check(&TokenKind::RParen) {
            args.push(self.parse_expr()?);
            while self.eat(&TokenKind::Comma) {
                args.push(self.parse_expr()?);
            }
        }
        self.expect(TokenKind::RParen, "`)`")?;
        Ok(Stmt::Write {
            args,
            line: tok.line,
            column: tok.column,
        })
    }

    fn parse_read(&mut self) -> Result<Stmt, ParseError> {
        let tok = self.advance();
        self.expect(TokenKind::LParen, "`(`")?;
        let mut targets = Vec::new();
        targets.push(self.parse_assign_target()?);
        while self.eat(&TokenKind::Comma) {
            targets.push(self.parse_assign_target()?);
        }
        self.expect(TokenKind::RParen, "`)`")?;
        Ok(Stmt::Read {
            targets,
            line: tok.line,
            column: tok.column,
        })
    }

    fn parse_return(&mut self) -> Result<Stmt, ParseError> {
        let tok = self.advance();
        // A bare `Retourner` is legal — it early-exits from a procedure.
        // The expression is present when the next token can start one;
        // block terminators and newlines mean "no value".
        let value = if matches!(
            self.peek(),
            TokenKind::Newline
                | TokenKind::Fin
                | TokenKind::FinSi
                | TokenKind::FinPour
                | TokenKind::FinTantQue
                | TokenKind::FinSelon
                | TokenKind::Sinon
                | TokenKind::Cas
                | TokenKind::Eof
        ) {
            None
        } else {
            Some(self.parse_expr()?)
        };
        Ok(Stmt::Return {
            value,
            line: tok.line,
            column: tok.column,
        })
    }

    // ----- Expressions (precedence climbing) -----

    fn parse_expr(&mut self) -> Result<Expr, ParseError> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_and()?;
        while self.check(&TokenKind::Ou) {
            let tok = self.advance();
            let right = self.parse_and()?;
            left = Expr::Binary {
                op: BinOp::Or,
                left: Box::new(left),
                right: Box::new(right),
                line: tok.line,
                column: tok.column,
            };
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_not()?;
        while self.check(&TokenKind::Et) {
            let tok = self.advance();
            let right = self.parse_not()?;
            left = Expr::Binary {
                op: BinOp::And,
                left: Box::new(left),
                right: Box::new(right),
                line: tok.line,
                column: tok.column,
            };
        }
        Ok(left)
    }

    fn parse_not(&mut self) -> Result<Expr, ParseError> {
        if self.check(&TokenKind::Non) {
            let tok = self.advance();
            let operand = self.parse_not()?;
            return Ok(Expr::Unary {
                op: UnOp::Not,
                operand: Box::new(operand),
                line: tok.line,
                column: tok.column,
            });
        }
        self.parse_comparison()
    }

    fn parse_comparison(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_additive()?;
        loop {
            let op = match self.peek() {
                TokenKind::Equal => BinOp::Eq,
                TokenKind::NotEqual => BinOp::Ne,
                TokenKind::Less => BinOp::Lt,
                TokenKind::Greater => BinOp::Gt,
                TokenKind::LessEq => BinOp::Le,
                TokenKind::GreaterEq => BinOp::Ge,
                _ => break,
            };
            let tok = self.advance();
            let right = self.parse_additive()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                line: tok.line,
                column: tok.column,
            };
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_multiplicative()?;
        loop {
            let op = match self.peek() {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            let tok = self.advance();
            let right = self.parse_multiplicative()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                line: tok.line,
                column: tok.column,
            };
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Mod => BinOp::Mod,
                TokenKind::Div => BinOp::IntDiv,
                _ => break,
            };
            let tok = self.advance();
            let right = self.parse_unary()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                line: tok.line,
                column: tok.column,
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        if self.check(&TokenKind::Minus) {
            let tok = self.advance();
            let operand = self.parse_unary()?;
            return Ok(Expr::Unary {
                op: UnOp::Neg,
                operand: Box::new(operand),
                line: tok.line,
                column: tok.column,
            });
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        let base = self.parse_primary_base()?;
        self.parse_postfix(base)
    }

    fn parse_postfix(&mut self, mut expr: Expr) -> Result<Expr, ParseError> {
        loop {
            if self.check(&TokenKind::Dot) {
                self.advance();
                let (field, tok) = self.expect_ident("nom de champ")?;
                expr = Expr::Field {
                    base: Box::new(expr),
                    field,
                    line: tok.line,
                    column: tok.column,
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_primary_base(&mut self) -> Result<Expr, ParseError> {
        let tok = self.current().clone();
        let line = tok.line;
        let column = tok.column;

        match &tok.kind {
            TokenKind::Integer(n) => {
                let n = *n;
                self.advance();
                Ok(Expr::Integer(n))
            }
            TokenKind::Real(n) => {
                let n = *n;
                self.advance();
                Ok(Expr::Real(n))
            }
            TokenKind::Str(s) => {
                let s = s.clone();
                self.advance();
                Ok(Expr::Str(s))
            }
            TokenKind::Vrai => {
                self.advance();
                Ok(Expr::Bool(true))
            }
            TokenKind::Faux => {
                self.advance();
                Ok(Expr::Bool(false))
            }
            TokenKind::LParen => {
                self.advance();
                let e = self.parse_expr()?;
                self.expect(TokenKind::RParen, "`)`")?;
                Ok(e)
            }
            TokenKind::Ident(_) | TokenKind::A => {
                let name = match &tok.kind {
                    TokenKind::Ident(s) => s.clone(),
                    TokenKind::A => "a".to_string(),
                    _ => unreachable!(),
                };
                self.advance();
                if self.eat(&TokenKind::LParen) {
                    let mut args = Vec::new();
                    if !self.check(&TokenKind::RParen) {
                        args.push(self.parse_expr()?);
                        while self.eat(&TokenKind::Comma) {
                            args.push(self.parse_expr()?);
                        }
                    }
                    self.expect(TokenKind::RParen, "`)`")?;
                    return Ok(Expr::Call { name, args, line, column });
                }
                if self.eat(&TokenKind::LBracket) {
                    let mut indices = vec![self.parse_expr()?];
                    while self.eat(&TokenKind::Comma) {
                        indices.push(self.parse_expr()?);
                    }
                    self.expect(TokenKind::RBracket, "`]`")?;
                    return Ok(Expr::Index { name, indices, line, column });
                }
                Ok(Expr::Ident { name, line, column })
            }
            // TokenKind::Ident(name) => {
            //     let name = name.clone();
            //     self.advance();
            //     Ok(Expr::Ident { name, line, column })
            // }
            _ => Err(ParseError::unexpected(&tok, "une expression")),
        }
    }

    // ----- Token stream helpers -----

    fn current(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn peek(&self) -> &TokenKind {
        &self.current().kind
    }

    fn peek_at(&self, offset: usize) -> Option<&TokenKind> {
        self.tokens.get(self.pos + offset).map(|t| &t.kind)
    }

    fn advance(&mut self) -> Token {
        let tok = self.tokens[self.pos].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn check(&self, kind: &TokenKind) -> bool {
        std::mem::discriminant(&self.current().kind) == std::mem::discriminant(kind)
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: TokenKind, what: &str) -> Result<Token, ParseError> {
        if std::mem::discriminant(&self.current().kind) == std::mem::discriminant(&kind) {
            Ok(self.advance())
        } else {
            Err(ParseError::unexpected(self.current(), what))
        }
    }

    fn expect_ident(&mut self, what: &str) -> Result<(String, Token), ParseError> {
        match &self.current().kind {
            TokenKind::Ident(name) => {
                let name = name.clone();
                let tok = self.advance();
                Ok((name, tok))
            }
            // `A` is a soft keyword: in a loop it means "to", elsewhere it's
            // the identifier `a`. This matters because `a` is a very common
            // variable name (e.g. `a, b : Réel`).
            TokenKind::A => {
                let tok = self.advance();
                Ok(("a".to_string(), tok))
            }
            _ => Err(ParseError::unexpected(self.current(), what)),
        }
    }

    fn skip_newlines(&mut self) {
        while self.check(&TokenKind::Newline) {
            self.advance();
        }
    }


    pub fn parse_repl(&mut self) -> Result<ReplInput, ParseError> {
        self.skip_newlines();

        // Try `name : Type` (declaration)
        let save = self.pos;
        if let Ok(decl) = self.try_parse_repl_decl() {
            return Ok(decl);
        }
        self.pos = save;

        // Try expression
        let save = self.pos;
        if let Ok(expr) = self.try_parse_repl_expr() {
            return Ok(expr);
        }
        self.pos = save;

        // Try statement
        let stmt = self.parse_stmt()?;
        self.skip_newlines();
        self.expect(TokenKind::Eof, "fin d'entrée")?;
        Ok(ReplInput::Stmt(stmt))
    }

    pub fn parse_repl_function(&mut self) -> Result<Function, ParseError> {
        let f = self.parse_function()?;
        self.skip_newlines();
        self.expect(TokenKind::Eof, "fin d'entrée")?;
        Ok(f)
    }

    fn try_parse_repl_decl(&mut self) -> Result<ReplInput, ParseError> {
        let (name, _) = self.expect_ident("nom de variable")?;
        self.expect(TokenKind::Colon, "`:`")?;
        let ty = self.parse_var_type()?;
        self.skip_newlines();
        self.expect(TokenKind::Eof, "fin d'entrée")?;
        Ok(ReplInput::Declaration(name, ty))
    }

    fn try_parse_repl_expr(&mut self) -> Result<ReplInput, ParseError> {
        let expr = self.parse_expr()?;
        self.skip_newlines();
        self.expect(TokenKind::Eof, "fin d'entrée")?;
        Ok(ReplInput::Expr(expr))
    }
}

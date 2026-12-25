//! Syntax only. Parsing never reads or changes a store.
mod lexer;
pub use lexer::{tokenize, Token};

#[derive(Debug, PartialEq)]
pub struct Error {
    pub offset: usize,
    pub message: &'static str,
}

#[derive(Debug, PartialEq)]
pub enum Statement {
    Create {
        table: String,
        columns: Vec<Column>,
    },
    Select {
        columns: Vec<String>,
        table: String,
        filter: Option<Expr>,
    },
    Insert {
        table: String,
        columns: Vec<String>,
        values: Vec<Expr>,
    },
    Update {
        table: String,
        assignments: Vec<(String, Expr)>,
        filter: Option<Expr>,
    },
    Delete {
        table: String,
        filter: Option<Expr>,
    },
}

#[derive(Debug, PartialEq)]
pub enum Expr {
    Column(String),
    Text(String),
    Integer(i64),
    Null,
    Negate(Box<Expr>),
    Binary(Box<Expr>, String, Box<Expr>),
}

#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Column {
    pub name: String,
    pub kind: Kind,
    pub primary: bool,
}

#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Integer,
    Text,
}

const KEYWORDS: &[&str] = &[
    "SELECT", "FROM", "WHERE", "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE", "AND", "OR",
    "NULL", "CREATE", "TABLE", "PRIMARY", "KEY",
];

/// Parse exactly one statement with an optional final semicolon.
pub fn parse(input: &str) -> Result<Statement, Error> {
    let tokens = tokenize(input)?;
    let mut p = Parser {
        tokens: &tokens,
        end: input.len(),
        budget: 128,
    };
    let statement = p.statement()?;
    p.take(";");
    if !p.tokens.is_empty() {
        return Err(p.error("unexpected trailing input"));
    }
    Ok(statement)
}

struct Parser<'a> {
    tokens: &'a [Token<'a>],
    end: usize,
    budget: usize,
}

impl Parser<'_> {
    fn error(&self, message: &'static str) -> Error {
        Error {
            offset: self.tokens.first().map_or(self.end, |t| t.span.start),
            message,
        }
    }

    fn peek(&self) -> &str {
        self.tokens.first().map_or("", |t| t.text)
    }

    fn take(&mut self, expected: &str) -> bool {
        if self.peek().eq_ignore_ascii_case(expected) {
            self.tokens = &self.tokens[1..];
            true
        } else {
            false
        }
    }

    fn expect(&mut self, expected: &'static str) -> Result<(), Error> {
        if self.take(expected) {
            Ok(())
        } else {
            Err(self.error(expected))
        }
    }

    fn name(&mut self) -> Result<String, Error> {
        let name = self.peek().to_ascii_uppercase();
        let valid = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
        if !valid || KEYWORDS.contains(&name.as_str()) {
            return Err(self.error("expected identifier"));
        }
        self.tokens = &self.tokens[1..];
        Ok(name.to_ascii_lowercase())
    }

    fn list<T>(&mut self, item: fn(&mut Self) -> Result<T, Error>) -> Result<Vec<T>, Error> {
        let mut items = vec![item(self)?];
        while self.take(",") {
            items.push(item(self)?);
        }
        Ok(items)
    }

    fn filter(&mut self) -> Result<Option<Expr>, Error> {
        if self.take("WHERE") {
            Ok(Some(self.expr(0)?))
        } else {
            Ok(None)
        }
    }

    fn statement(&mut self) -> Result<Statement, Error> {
        if self.take("CREATE") {
            self.expect("TABLE")?;
            let table = self.name()?;
            self.expect("(")?;
            let columns = self.list(|p| {
                let name = p.name()?;
                let kind = if p.take("INTEGER") || p.take("INT") {
                    Kind::Integer
                } else if p.take("TEXT") {
                    Kind::Text
                } else {
                    return Err(p.error("expected INTEGER or TEXT"));
                };
                let primary = p.take("PRIMARY");
                if primary {
                    p.expect("KEY")?;
                }
                Ok(Column {
                    name,
                    kind,
                    primary,
                })
            })?;
            self.expect(")")?;
            Ok(Statement::Create { table, columns })
        } else if self.take("SELECT") {
            let columns = if self.take("*") {
                vec!["*".to_owned()]
            } else {
                self.list(Self::name)?
            };
            self.expect("FROM")?;
            Ok(Statement::Select {
                columns,
                table: self.name()?,
                filter: self.filter()?,
            })
        } else if self.take("INSERT") {
            self.expect("INTO")?;
            let table = self.name()?;
            let columns = if self.take("(") {
                let names = self.list(Self::name)?;
                self.expect(")")?;
                names
            } else {
                Vec::new()
            };
            self.expect("VALUES")?;
            self.expect("(")?;
            let values = self.list(|p| p.expr(0))?;
            self.expect(")")?;
            if !columns.is_empty() && columns.len() != values.len() {
                return Err(self.error("column and value counts differ"));
            }
            Ok(Statement::Insert {
                table,
                columns,
                values,
            })
        } else if self.take("UPDATE") {
            let table = self.name()?;
            self.expect("SET")?;
            let assignments = self.list(|p| {
                let name = p.name()?;
                p.expect("=")?;
                Ok((name, p.expr(0)?))
            })?;
            Ok(Statement::Update {
                table,
                assignments,
                filter: self.filter()?,
            })
        } else {
            if !self.take("DELETE") {
                return Err(self.error("expected SQL statement"));
            }
            self.expect("FROM")?;
            Ok(Statement::Delete {
                table: self.name()?,
                filter: self.filter()?,
            })
        }
    }

    // Bound both recursive parsing and the depth of left-associated trees.
    fn expr(&mut self, min: u8) -> Result<Expr, Error> {
        if self.budget == 0 {
            return Err(self.error("expression limit exceeded"));
        }
        self.budget -= 1;
        let mut left = if self.take("(") {
            let inner = self.expr(0)?;
            self.expect(")")?;
            inner
        } else if self.take("-") {
            Expr::Negate(Box::new(self.expr(6)?))
        } else if self.take("NULL") {
            Expr::Null
        } else if self.peek().starts_with('\'') {
            let s = self.peek();
            let text = s[1..s.len() - 1].replace("''", "'");
            self.tokens = &self.tokens[1..];
            Expr::Text(text)
        } else if self.peek().starts_with(|c: char| c.is_ascii_digit()) {
            let n = self.peek().parse().map_err(|_| self.error("overflow"))?;
            self.tokens = &self.tokens[1..];
            Expr::Integer(n)
        } else {
            Expr::Column(self.name()?)
        };
        loop {
            let op = self.peek().to_ascii_uppercase();
            let precedence = match op.as_str() {
                "OR" => 1,
                "AND" => 2,
                "=" | "!=" | "<>" | "<" | ">" | "<=" | ">=" => 3,
                "+" | "-" => 4,
                "*" | "/" => 5,
                _ => break,
            };
            if precedence < min {
                break;
            }
            self.tokens = &self.tokens[1..];
            let right = self.expr(precedence + 1)?;
            left = Expr::Binary(Box::new(left), op, Box::new(right));
        }
        Ok(left)
    }
}

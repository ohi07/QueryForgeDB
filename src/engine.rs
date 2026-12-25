//! Single-table SQL execution over the snapshot store.
use crate::sql::{parse, Column, Expr, Kind, Statement};
use crate::storage::MemoryStore;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Value {
    Integer(i64),
    Text(String),
    Null,
    Bool(bool),
}

use Value::*;

#[derive(Debug, PartialEq)]
pub enum Output {
    Created,
    Affected(usize),
    Rows(Vec<String>, Vec<Vec<Value>>),
}

#[derive(Serialize, Deserialize)]
struct Table {
    columns: Vec<Column>,
    rows: Vec<Vec<Value>>,
}

type Res<T> = Result<T, String>;

fn index(cols: &[Column], name: &str) -> Res<usize> {
    cols.iter()
        .position(|c| c.name == name)
        .ok_or_else(|| format!("unknown column {name}"))
}

fn validate(t: &Table) -> Res<()> {
    let mut names = HashSet::new();
    if t.columns.is_empty() || t.columns.iter().any(|c| !names.insert(&c.name)) {
        return Err("missing or duplicate column".into());
    }
    if t.columns.iter().filter(|c| c.primary).count() > 1 {
        return Err("multiple primary keys".into());
    }
    let mut keys = HashSet::new();
    for row in &t.rows {
        if row.len() != t.columns.len() {
            return Err("invalid row width".into());
        }
        for (c, v) in t.columns.iter().zip(row) {
            if c.primary && (*v == Null || !keys.insert(v)) {
                return Err("null or duplicate primary key".into());
            }
            match (&c.kind, v) {
                (_, Null) | (Kind::Integer, Integer(_)) | (Kind::Text, Text(_)) => {}
                _ => return Err(format!("wrong type for {}", c.name)),
            }
        }
    }
    Ok(())
}

// Resolve names even if no rows match.
fn bind(cols: &[Column], expr: &Expr) -> Res<()> {
    match expr {
        Expr::Column(name) => index(cols, name).map(|_| ()),
        Expr::Negate(inner) => bind(cols, inner),
        Expr::Binary(a, _, b) => {
            bind(cols, a)?;
            bind(cols, b)
        }
        _ => Ok(()),
    }
}

fn binary(a: Value, op: &str, b: Value) -> Res<Value> {
    if op == "AND" || op == "OR" {
        let decisive = Bool(op == "OR");
        return match (&a, &b) {
            (Bool(_) | Null, Bool(_) | Null) if a == decisive || b == decisive => Ok(decisive),
            (Bool(_) | Null, Bool(_) | Null) if a == Null || b == Null => Ok(Null),
            (Bool(_), Bool(_)) => Ok(a),
            _ => Err("expected boolean operands".into()),
        };
    }
    if a == Null || b == Null {
        return Ok(Null);
    }
    if matches!(op, "+" | "-" | "*" | "/") {
        let (Integer(x), Integer(y)) = (a, b) else {
            return Err("expected integers".into());
        };
        return match op {
            "+" => x.checked_add(y),
            "-" => x.checked_sub(y),
            "*" => x.checked_mul(y),
            _ => x.checked_div(y),
        }
        .map(Integer)
        .ok_or_else(|| "overflow or division by zero".into());
    }
    let order = match (a, b) {
        (Integer(x), Integer(y)) => x.cmp(&y),
        (Text(x), Text(y)) => x.cmp(&y),
        _ => return Err("incompatible comparison".into()),
    };
    Ok(Bool(match op {
        "=" => order.is_eq(),
        "<>" | "!=" => !order.is_eq(),
        "<" => order.is_lt(),
        ">" => order.is_gt(),
        "<=" => order.is_le(),
        ">=" => order.is_ge(),
        _ => return Err("unknown operator".into()),
    }))
}

fn eval(cols: &[Column], row: &[Value], expr: &Expr) -> Res<Value> {
    match expr {
        Expr::Column(name) => Ok(row[index(cols, name)?].clone()),
        Expr::Integer(n) => Ok(Integer(*n)),
        Expr::Text(s) => Ok(Text(s.clone())),
        Expr::Null => Ok(Null),
        Expr::Negate(v) => binary(Integer(0), "-", eval(cols, row, v)?),
        Expr::Binary(a, op, b) => binary(eval(cols, row, a)?, op, eval(cols, row, b)?),
    }
}

fn matches_filter(cols: &[Column], row: &[Value], filter: &Option<Expr>) -> Res<bool> {
    match filter {
        None => Ok(true),
        Some(expr) => match eval(cols, row, expr)? {
            Bool(b) => Ok(b),
            Null => Ok(false),
            _ => Err("WHERE expects a predicate".into()),
        },
    }
}

fn targets(cols: &[Column], names: &[String]) -> Res<Vec<usize>> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for name in names {
        if !seen.insert(name) {
            return Err("duplicate target".into());
        }
        result.push(index(cols, name)?);
    }
    Ok(result)
}

/// Decode a private table copy. Publish only after all affected rows validate.
pub fn execute(db: &mut MemoryStore, sql: &str) -> Res<Output> {
    use Statement::*;
    let stmt = parse(sql).map_err(|e| format!("byte {}: {}", e.offset, e.message))?;
    let name = match &stmt {
        Create { table, .. }
        | Select { table, .. }
        | Insert { table, .. }
        | Update { table, .. }
        | Delete { table, .. } => table,
    };
    let key = [b"\xffsql/".as_slice(), name.as_bytes()].concat();
    let stored = db.get(&key);
    let mut t: Table = match stored {
        Some(_) if matches!(stmt, Create { .. }) => return Err("table exists".into()),
        Some(data) => serde_json::from_slice(data).map_err(|e| e.to_string())?,
        None if matches!(stmt, Create { .. }) => Table {
            columns: Vec::new(),
            rows: Vec::new(),
        },
        None => return Err("unknown table".into()),
    };
    if stored.is_some() {
        validate(&t)?;
    }
    let cols = &t.columns;
    match &stmt {
        Select {
            filter: Some(e), ..
        }
        | Update {
            filter: Some(e), ..
        }
        | Delete {
            filter: Some(e), ..
        } => bind(cols, e)?,
        _ => {}
    }
    let result = match stmt {
        Create { columns, .. } => {
            t.columns = columns;
            Output::Created
        }
        Insert {
            columns, values, ..
        } => {
            let ids = if columns.is_empty() {
                (0..cols.len()).collect()
            } else {
                targets(cols, &columns)?
            };
            if ids.len() != values.len() {
                return Err("wrong value count".into());
            }
            let mut row = vec![Null; cols.len()];
            for (i, expr) in ids.into_iter().zip(values) {
                row[i] = eval(&[], &[], &expr)?;
            }
            t.rows.push(row);
            Output::Affected(1)
        }
        Select {
            mut columns,
            filter,
            ..
        } => {
            if columns[0] == "*" {
                columns = cols.iter().map(|c| c.name.clone()).collect();
            }
            let ids = targets(cols, &columns)?;
            let mut rows = Vec::new();
            for row in &t.rows {
                if matches_filter(cols, row, &filter)? {
                    rows.push(ids.iter().map(|&i| row[i].clone()).collect());
                }
            }
            return Ok(Output::Rows(columns, rows));
        }
        Update {
            assignments,
            filter,
            ..
        } => {
            let (names, exprs): (Vec<_>, Vec<_>) = assignments.into_iter().unzip();
            let ids = targets(cols, &names)?;
            for expr in &exprs {
                bind(cols, expr)?;
            }
            let mut count = 0;
            for row in &mut t.rows {
                if matches_filter(cols, row, &filter)? {
                    let old = row.clone();
                    for (&i, expr) in ids.iter().zip(&exprs) {
                        row[i] = eval(cols, &old, expr)?;
                    }
                    count += 1;
                }
            }
            Output::Affected(count)
        }
        Delete { filter, .. } => {
            let mut kept = Vec::new();
            let n = t.rows.len();
            for row in t.rows {
                if !matches_filter(cols, &row, &filter)? {
                    kept.push(row);
                }
            }
            t.rows = kept;
            Output::Affected(n - t.rows.len())
        }
    };
    validate(&t)?;
    let data = serde_json::to_vec(&t).map_err(|e| e.to_string())?;
    if data.len() > 16 * 1024 * 1024 {
        return Err("table exceeds snapshot field limit".into());
    }
    db.put(&key, &data);
    Ok(result)
}

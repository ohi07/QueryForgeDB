use queryforgedb::sql::{parse, tokenize, Expr, Statement};

#[test]
fn spans_are_utf8_byte_offsets() {
    let tokens = tokenize(" '猫' <= 42").unwrap();
    assert_eq!(tokens[0].span, 1..6);
    assert_eq!(tokens[1].text, "<=");
    assert_eq!(tokens[2].span, 10..12);
    assert_eq!(tokenize("'猫' @").unwrap_err().offset, 6);
    assert_eq!(tokenize("  'open").unwrap_err().offset, 2);
}

#[test]
fn quoted_values_and_case() {
    let sql = "InSeRt INTO T (A, B) VALUES ('O''Brien; 猫', NULL);";
    assert_eq!(
        parse(sql).unwrap(),
        Statement::Insert {
            table: "t".into(),
            columns: vec!["a".into(), "b".into()],
            values: vec![Expr::Text("O'Brien; 猫".into()), Expr::Null],
        }
    );
}

fn parts<'a>(expr: &'a Expr, expected: &str) -> (&'a Expr, &'a Expr) {
    let Expr::Binary(left, op, right) = expr else {
        panic!("expected binary expression");
    };
    assert_eq!(op, expected);
    (left, right)
}

#[test]
fn precedence_and_associativity() {
    let sql = "SELECT a,b FROM t WHERE a=1 OR b>=2 AND x+3*4-5-6=7";
    let Statement::Select {
        filter: Some(expr), ..
    } = parse(sql).unwrap()
    else {
        panic!();
    };
    let (a, b) = parts(&expr, "OR");
    parts(a, "=");
    let (c, d) = parts(b, "AND");
    parts(c, ">=");
    let (e, _) = parts(d, "=");
    let (f, _) = parts(e, "-");
    let (g, _) = parts(f, "-");
    let (_, h) = parts(g, "+");
    parts(h, "*");
}

#[test]
fn update_and_delete() {
    let sql = "UPDATE t SET n=(1+2)*3, v=-4 WHERE id<>0;";
    let Statement::Update { assignments, .. } = parse(sql).unwrap() else {
        panic!();
    };
    assert_eq!(assignments.len(), 2);
    parts(parts(&assignments[0].1, "*").0, "+");
    assert!(matches!(assignments[1].1, Expr::Negate(_)));
    let delete = parse("DELETE FROM t").unwrap();
    assert!(matches!(delete, Statement::Delete { .. }));
}

#[test]
fn invalid_queries() {
    for sql in [
        "",
        "SELECT FROM t",
        "SELECT * FROM t WHERE",
        "INSERT INTO t (a,b) VALUES (1)",
        "UPDATE t SET a=",
        "DELETE FROM t WHERE (x=1",
        "SELECT * FROM t WHERE id=99999999999999999999999",
        "SELECT * FROM t WHERE id=1xyz",
    ] {
        assert!(parse(sql).is_err(), "{sql}");
    }
    let sql = "SELECT * FROM t; DELETE FROM t";
    assert_eq!(parse(sql).unwrap_err().offset, 17);
    let deep = format!("DELETE FROM t WHERE {}1", "(".repeat(10000));
    assert_eq!(
        parse(&deep).unwrap_err().message,
        "expression limit exceeded"
    );
}

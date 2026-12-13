use rrflow_ql::parse;

#[test]
fn select_relationship_join_uses_the_existing_relational_query_contract() {
    let select = parse("SELECT left.id, right.to_id FROM record:document JOIN relation:depends_on ON id = from_id AT VALID $when KNOWN HEAD WHERE left.status = $status LIMIT 10").unwrap();
    let established = parse("FROM record:document JOIN relation:depends_on ON id = from_id AT VALID $when KNOWN HEAD WHERE left.status = $status PROJECT left.id, right.to_id LIMIT 10").unwrap();
    assert_eq!(select, established);
    assert_eq!(select.canonical(), established.canonical());
}

#[test]
fn select_rejects_ambiguous_projection_and_unsupported_sql() {
    for input in [
        "SELECT FROM record:document AT VALID 1 KNOWN HEAD",
        "SELECT id, FROM record:document AT VALID 1 KNOWN HEAD",
        "SELECT * FROM record:document AT VALID 1 KNOWN HEAD PROJECT id",
        // HAVING keeps groups, so it needs them; a derived table is not built.
        "SELECT id FROM record:document AT VALID 1 KNOWN HEAD HAVING id = 1",
        "SELECT id FROM (FROM record:document AT VALID 1 KNOWN HEAD PROJECT id) AT VALID 1 KNOWN HEAD",
        "SELECT id * 2 FROM record:document AT VALID 1 KNOWN HEAD",
        "SELECT id FROM record:document AT VALID 1 KNOWN HEAD WHERE status =",
        "SELECT * FROM traverse:edge START node:a DIRECTION OUTGOING DEPTH 2 AT VALID 1 KNOWN HEAD",
    ] {
        assert!(parse(input).is_err(), "unexpectedly accepted: {input}");
    }
}

#[test]
fn select_takes_having_left_join_computed_columns_and_subqueries() {
    for (select, established) in [
        (
            "SELECT status, COUNT(*) FROM record:document AT VALID 1 KNOWN HEAD GROUP BY status HAVING count > 1",
            "FROM record:document AT VALID 1 KNOWN HEAD PROJECT status, COUNT(*) GROUP BY status HAVING count > 1",
        ),
        (
            "SELECT left.id, upper(right.kind) AS kind FROM record:document LEFT JOIN relation:depends_on ON id = from_id AT VALID 1 KNOWN HEAD",
            "FROM record:document LEFT JOIN relation:depends_on ON id = from_id AT VALID 1 KNOWN HEAD PROJECT left.id, upper(right.kind) AS kind",
        ),
        (
            "SELECT id FROM record:document AT VALID 1 KNOWN HEAD WHERE id IN (SELECT from_id FROM relation:depends_on AT VALID 1 KNOWN HEAD)",
            "FROM record:document AT VALID 1 KNOWN HEAD WHERE id IN (FROM relation:depends_on AT VALID 1 KNOWN HEAD PROJECT from_id) PROJECT id",
        ),
    ] {
        let select = parse(select).unwrap_or_else(|error| panic!("{select}: {error}"));
        assert_eq!(select, parse(established).unwrap(), "{established}");
        assert_eq!(parse(&select.canonical()).unwrap(), select);
    }
}

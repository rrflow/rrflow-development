use rrflow_core::{RuntimeType, RuntimeValue};
use rrflow_ql::{
    parse, parse_transaction_program, ComparisonOperator, Condition, CursorExpr, Filter,
    NearestTarget, OrderKey, Projection, Query, Source, TemporalSelector, TimeExpr,
    TransactionDisposition, ValueExpr, VectorMetric, WalkStart,
};

fn compare(field: &str, comparison: ComparisonOperator, value: RuntimeValue) -> Filter {
    Filter {
        field: field.into(),
        comparison,
        value: ValueExpr::Literal(value),
    }
}

#[test]
fn order_by_offset_and_count_round_trip_to_one_canonical_form() {
    let query = parse(
        "from record:task at valid 1 known head where done = false order by priority desc, owner nulls first project id limit 10 offset 20",
    )
    .unwrap();
    assert_eq!(
        query.order,
        vec![
            OrderKey::new("priority", true),
            OrderKey {
                field: "owner".into(),
                descending: false,
                nulls_first: true,
            },
        ]
    );
    assert_eq!((query.limit, query.offset), (Some(10), Some(20)));
    assert_eq!(
        query.canonical(),
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE done = false PROJECT id ORDER BY priority DESC, owner ASC NULLS FIRST LIMIT 10 OFFSET 20"
    );
    assert_eq!(parse(&query.canonical()).unwrap(), query);
    // PostgreSQL's default null placement is not written out.
    assert_eq!(
        parse("FROM record:task AT VALID 1 KNOWN HEAD PROJECT * ORDER BY a ASC NULLS LAST, b DESC NULLS FIRST")
            .unwrap()
            .canonical(),
        "FROM record:task AT VALID 1 KNOWN HEAD PROJECT * ORDER BY a ASC, b DESC"
    );

    let counted =
        parse("SELECT COUNT(*) FROM record:task AT VALID 1 KNOWN HEAD WHERE done = false").unwrap();
    assert_eq!(counted.projection, Projection::count());
    assert_eq!(
        counted.canonical(),
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE done = false PROJECT COUNT(*)"
    );
    // `count` without parentheses is still a field.
    assert_eq!(
        parse("FROM record:task AT VALID 1 KNOWN HEAD PROJECT count, id")
            .unwrap()
            .projection,
        Projection::Fields(vec!["count".into(), "id".into()])
    );
}

#[test]
fn where_parses_or_not_and_in_with_sql_precedence_and_keeps_plain_and_unchanged() {
    let plain = "FROM record:task AT VALID 1 KNOWN HEAD WHERE a = 1 AND b != \"x\" PROJECT *";
    let parsed = parse(plain).unwrap();
    assert_eq!(parsed.filters.len(), 2);
    assert!(parsed.conditions.is_empty());
    assert_eq!(parsed.canonical(), plain);

    let query = parse(
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE owner = \"x\" AND (priority > 2 OR NOT done = true AND owner IN (\"a\", \"b\", null)) AND priority NOT IN (7) PROJECT id",
    )
    .unwrap();
    assert_eq!(
        query.filters,
        vec![compare(
            "owner",
            ComparisonOperator::Equal,
            RuntimeValue::String("x".into())
        )]
    );
    assert_eq!(
        query.conditions,
        vec![
            Condition::Any {
                members: vec![
                    Condition::Compare(compare(
                        "priority",
                        ComparisonOperator::GreaterThan,
                        RuntimeValue::Unsigned(2)
                    )),
                    Condition::All {
                        members: vec![
                            Condition::Not {
                                member: Box::new(Condition::Compare(compare(
                                    "done",
                                    ComparisonOperator::Equal,
                                    RuntimeValue::Bool(true)
                                ))),
                            },
                            Condition::In {
                                field: "owner".into(),
                                values: vec![
                                    ValueExpr::Literal(RuntimeValue::String("a".into())),
                                    ValueExpr::Literal(RuntimeValue::String("b".into())),
                                    ValueExpr::Literal(RuntimeValue::Null),
                                ],
                            },
                        ],
                    },
                ],
            },
            Condition::Not {
                member: Box::new(Condition::In {
                    field: "priority".into(),
                    values: vec![ValueExpr::Literal(RuntimeValue::Unsigned(7))],
                }),
            },
        ]
    );
    assert_eq!(
        query.canonical(),
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE owner = \"x\" AND (priority > 2 OR NOT done = true AND owner IN (\"a\", \"b\", null)) AND NOT priority IN (7) PROJECT id"
    );
    assert_eq!(parse(&query.canonical()).unwrap(), query);

    for source in [
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE a = 1 OR b = 2 OR (c = 3 OR d = 4) PROJECT *",
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE NOT (a = 1 AND b = 2) AND NOT NOT c = 3 PROJECT *",
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE (a = 1 AND (b = 2 AND c = 3)) OR d IN ($ids) PROJECT *",
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE NOT (a = 1 OR b = 2) PROJECT *",
    ] {
        let first = parse(source).unwrap_or_else(|error| panic!("{source}: {error}"));
        assert_eq!(parse(&first.canonical()).unwrap(), first, "{source}");
    }
    // Parentheses that change nothing are not kept: an OR inside an OR is one OR.
    let flattened =
        parse("FROM record:task AT VALID 1 KNOWN HEAD WHERE a = 1 OR (b = 2 OR c = 3) PROJECT *")
            .unwrap();
    assert!(
        matches!(&flattened.conditions[..], [Condition::Any { members }] if members.len() == 3)
    );
}

#[test]
fn ordering_counting_and_conditions_refuse_what_they_cannot_mean() {
    let deep = format!(
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE {}a = 1{} PROJECT *",
        "(".repeat(40),
        ")".repeat(40)
    );
    let negated = format!(
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE {}a = 1 PROJECT *",
        "NOT ".repeat(40)
    );
    let wide = format!(
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE a IN ({}) PROJECT *",
        vec!["1"; 1025].join(", ")
    );
    for source in [
        "FROM record:task AT VALID 1 KNOWN HEAD PROJECT * ORDER BY a ORDER BY b",
        "FROM record:task AT VALID 1 KNOWN HEAD PROJECT * OFFSET 1 OFFSET 2",
        "FROM record:task AT VALID 1 KNOWN HEAD PROJECT COUNT(*) LIMIT 1",
        "FROM record:task AT VALID 1 KNOWN HEAD PROJECT COUNT(*) ORDER BY a",
        "FROM record:task AT VALID 1 KNOWN HEAD PROJECT COUNT(*) OFFSET 1",
        "FROM record:task AT VALID 1 KNOWN HEAD PROJECT COUNT(id",
        "FROM record:task AT VALID 1 KNOWN HEAD PROJECT SUM(a) AS",
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE (title MATCH \"x\" OR a = 1) PROJECT *",
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE NOT title MATCH \"x\" PROJECT *",
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE title MATCH \"x\" PROJECT * ORDER BY a",
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE a IN () PROJECT *",
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE (a = 1 PROJECT *",
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE a = 1) PROJECT *",
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE a NOT = 1 PROJECT *",
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE NOT PROJECT *",
        "FROM record:task AT VALID 1 KNOWN HEAD PROJECT * ORDER BY a, a",
        "FROM record:task AT VALID 1 KNOWN HEAD PROJECT * ORDER BY",
        "FROM record:task AT VALID 1 KNOWN HEAD PROJECT * ORDER a",
        "FROM record:task AT VALID 1 KNOWN HEAD PROJECT * ORDER BY a NULLS MIDDLE",
        "FROM record:task AT VALID 1 KNOWN HEAD PROJECT * OFFSET",
        &deep,
        &negated,
        &wide,
    ] {
        let error = parse(source).expect_err(source);
        assert!(!error.message.is_empty(), "{source}");
        assert!(error.offset <= source.len(), "{source}");
    }
}

#[test]
fn group_by_parses_canonically_with_default_and_given_names() {
    let query = parse(
        "SELECT SUM(points) AS total, team, COUNT(*), AVG(points) FROM record:task AT VALID 1 KNOWN HEAD WHERE done = false GROUP BY team ORDER BY total DESC LIMIT 3",
    )
    .unwrap();
    let Projection::Aggregate(aggregation) = &query.projection else {
        panic!("not an aggregation: {:?}", query.projection);
    };
    assert_eq!(aggregation.group_by, ["team"]);
    assert_eq!(
        aggregation
            .outputs
            .iter()
            .map(|output| output.alias.as_str())
            .collect::<Vec<_>>(),
        ["total", "count", "avg_points"]
    );
    // Keys first, then totals; a default name is not written out.
    assert_eq!(
        query.canonical(),
        "FROM record:task AT VALID 1 KNOWN HEAD WHERE done = false PROJECT team, SUM(points) AS total, COUNT(*), AVG(points) GROUP BY team ORDER BY total DESC LIMIT 3"
    );
    assert_eq!(parse(&query.canonical()).unwrap(), query);
    // `sum` without parentheses is still a field, and a key may stand alone.
    let distinct =
        parse("FROM record:task AT VALID 1 KNOWN HEAD PROJECT sum GROUP BY sum").unwrap();
    assert_eq!(
        distinct.canonical(),
        "FROM record:task AT VALID 1 KNOWN HEAD PROJECT sum GROUP BY sum"
    );
}

#[test]
fn deterministic_condition_corpus_never_panics() {
    let seed = "FROM record:task AT VALID 1 KNOWN HEAD WHERE NOT (a = 1 OR b IN (2, null)) PROJECT COUNT(*)";
    let alphabet = ['(', ')', ' ', ',', 'N', 'O', '*', '$', '\"', '='];
    for index in 0..4096usize {
        let mut candidate = seed.to_owned();
        let boundary = candidate
            .char_indices()
            .nth(index % candidate.chars().count())
            .map_or(candidate.len(), |(offset, _)| offset);
        candidate.insert(boundary, alphabet[index % alphabet.len()]);
        if let Ok(query) = parse(&candidate) {
            assert_eq!(parse(&query.canonical()).unwrap(), query, "{candidate}");
        }
    }
}

#[test]
fn traversal_targets_parse_canonically_and_must_differ_from_the_start() {
    let text = "from traverse:edge start node:alpha to node:\"cursor:7\" direction both depth 4 at valid 1 known head project path";
    let query = parse(text).unwrap();
    let Source::Traversal { target, .. } = &query.source else {
        panic!("expected traversal")
    };
    assert_eq!(target.as_ref().unwrap().id.as_str(), "cursor:7");
    let canonical = query.canonical();
    assert_eq!(
        canonical,
        "FROM traverse:edge START node:alpha TO node:\"cursor:7\" DIRECTION BOTH DEPTH 4 AT VALID 1 KNOWN HEAD PROJECT path"
    );
    assert_eq!(parse(&canonical).unwrap(), query);
    for invalid in [
        "FROM traverse:edge START node:alpha TO node:alpha DIRECTION BOTH DEPTH 4 AT VALID 1 KNOWN HEAD PROJECT path",
        "FROM traverse:edge START node:alpha TO DIRECTION BOTH DEPTH 4 AT VALID 1 KNOWN HEAD PROJECT path",
        "FROM traverse:edge START node:alpha TO node DIRECTION BOTH DEPTH 4 AT VALID 1 KNOWN HEAD PROJECT path",
    ] {
        assert!(parse(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn edge_filters_parse_canonically_and_take_only_literals() {
    let text = "from traverse:road start town:a direction outgoing depth 3 edge where weight < 5 and label != \"toll\" at valid 1 known head project node_id";
    let query = parse(text).unwrap();
    let Source::Traversal { edge_filters, .. } = &query.source else {
        panic!("expected traversal")
    };
    assert_eq!(edge_filters.len(), 2);
    let canonical = query.canonical();
    assert_eq!(
        canonical,
        "FROM traverse:road START town:a DIRECTION OUTGOING DEPTH 3 EDGE WHERE weight < 5 AND label != \"toll\" AT VALID 1 KNOWN HEAD PROJECT node_id"
    );
    assert_eq!(parse(&canonical).unwrap(), query);
    for invalid in [
        "FROM traverse:road START town:a DIRECTION OUTGOING DEPTH 3 EDGE WHERE weight < $limit AT VALID 1 KNOWN HEAD PROJECT node_id",
        "FROM traverse:road START town:a DIRECTION OUTGOING DEPTH 3 EDGE WHERE label MATCH \"toll\" AT VALID 1 KNOWN HEAD PROJECT node_id",
        "FROM traverse:road START town:a DIRECTION OUTGOING DEPTH 3 EDGE WHERE AT VALID 1 KNOWN HEAD PROJECT node_id",
        "FROM traverse:road START town:a DIRECTION OUTGOING DEPTH 3 EDGE weight < 5 AT VALID 1 KNOWN HEAD PROJECT node_id",
    ] {
        assert!(parse(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn patterns_parse_canonically_and_take_one_to_eight_steps() {
    let text = "from pattern start person:ann step works_at outgoing edge where since < 2020 step located_in outgoing at valid 1 known head project node_id, path";
    let query = parse(text).unwrap();
    let Source::Pattern {
        start: WalkStart::One(start),
        steps,
    } = &query.source
    else {
        panic!("expected a pattern from one record")
    };
    assert_eq!(start.id.as_str(), "ann");
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].edge_filters.len(), 1);
    let canonical = query.canonical();
    assert_eq!(
        canonical,
        "FROM pattern START person:ann STEP works_at OUTGOING EDGE WHERE since < 2020 STEP located_in OUTGOING AT VALID 1 KNOWN HEAD PROJECT node_id, path"
    );
    assert_eq!(parse(&canonical).unwrap(), query);
    let nine = " STEP knows BOTH".repeat(9);
    let eight = " STEP knows BOTH".repeat(8);
    assert!(parse(&format!(
        "FROM pattern START person:ann{eight} AT VALID 1 KNOWN HEAD PROJECT node_id"
    ))
    .is_ok());
    for invalid in [
        "FROM pattern START person:ann AT VALID 1 KNOWN HEAD PROJECT node_id".to_owned(),
        format!("FROM pattern START person:ann{nine} AT VALID 1 KNOWN HEAD PROJECT node_id"),
        "FROM pattern START person:ann STEP knows SIDEWAYS AT VALID 1 KNOWN HEAD PROJECT node_id".to_owned(),
        "FROM pattern START person:ann STEP knows BOTH EDGE WHERE since < $year AT VALID 1 KNOWN HEAD PROJECT node_id".to_owned(),
        "FROM pattern:knows START person:ann STEP knows BOTH AT VALID 1 KNOWN HEAD PROJECT node_id".to_owned(),
        "SELECT node_id FROM pattern START person:ann STEP knows BOTH AT VALID 1 KNOWN HEAD".to_owned(),
    ] {
        assert!(parse(&invalid).is_err(), "{invalid}");
    }
}

#[test]
fn traversal_start_ids_round_trip_exactly_when_quoted() {
    let ids = [
        "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef",
        "0000000000000000000000000000000000000000000000000000000000000000",
        "123",
        "cursor:7",
        "a-b.c_d",
    ];
    for id in ids {
        let encoded = serde_json::to_string(id).unwrap();
        let text = format!("FROM traverse:edge START node:{encoded} DIRECTION OUTGOING DEPTH 1 AT VALID 1 KNOWN HEAD PROJECT node_id");
        let query = parse(&text).unwrap_or_else(|error| panic!("{text}: {error}"));
        let Source::Traversal {
            start: WalkStart::One(start),
            ..
        } = &query.source
        else {
            panic!("expected a traversal from one record")
        };
        assert_eq!(start.id.as_str(), id);
        let canonical = query.canonical();
        assert_eq!(parse(&canonical).unwrap(), query, "{canonical}");
    }
    let simple = "FROM traverse:edge START node:alpha DIRECTION OUTGOING DEPTH 1 AT VALID 1 KNOWN HEAD PROJECT node_id";
    assert_eq!(parse(simple).unwrap().canonical(), simple);
    for invalid in [
        "\"\"",
        "\"\\u0000\"",
        "\"\0\"",
        "\"node:with spaces\"",
        "\"quote\\\"and\\\\slash\"",
        "\"λ source\"",
        "\"line\\nbreak\\tvalue\"",
        "\"cursor:007\"",
    ] {
        let text = format!("FROM traverse:edge START node:{invalid} DIRECTION OUTGOING DEPTH 1 AT VALID 1 KNOWN HEAD PROJECT node_id");
        assert!(parse(&text).is_err(), "{text}");
    }
}

#[test]
fn parser_corpus_round_trips_to_one_canonical_form() {
    let corpus = [
        "FROM record:document AT VALID 100 KNOWN HEAD PROJECT *",
        "from relation:depends_on at valid $when known $cursor where state = \"open\" project id, from_id limit 20 explain contract",
        "FROM event:tool_result AT VALID 99 KNOWN 42 WHERE ok = true AND retries = 2 PROJECT cursor, ok",
        "FROM event:tool_result AT VALID 99 KNOWN 42 WHERE retries >= 2 AND retries < 5 PROJECT cursor, retries",
        "FROM claim:status AT VALID 1000 KNOWN HEAD WHERE object = \"ready\" PROJECT subject, object",
        "FROM claim AT VALID 0 KNOWN 0 PROJECT * LIMIT 1",
        "FROM series:metric AT VALID 1000 KNOWN HEAD WHERE series_id = \"latency\" PROJECT observed_at, value",
        "FROM geo:location AT VALID 1000 KNOWN HEAD PROJECT subject_id, geometry_kind",
        "FROM record:document AT VALID 100 KNOWN HEAD WHERE title MATCH \"frontier runtime\" PROJECT id, title LIMIT 5",
        "FROM traverse:depends_on START document:a DIRECTION OUTGOING DEPTH 4 AT VALID 1000 KNOWN HEAD PROJECT node_id, depth, path",
        "FROM record:document JOIN relation:depends_on ON id = from_id AT VALID 1000 KNOWN HEAD WHERE right.strength = \"hard\" PROJECT left.id, right.to_id",
        "FROM record:document AT VALID 100 KNOWN HEAD WHERE status = \"open\" PROJECT id EXPLAIN ANALYZE",
    ];
    for source in corpus {
        let first = parse(source).unwrap_or_else(|error| panic!("{source}: {error}"));
        let canonical = first.canonical();
        let second = parse(&canonical).unwrap();
        assert_eq!(first, second, "canonical query: {canonical}");
    }
}

#[test]
fn explain_analyze_is_distinct_canonical_and_strict() {
    let analyzed =
        parse("from record:document at valid 100 known head project id explain analyze").unwrap();
    assert!(analyzed.explain_analyze);
    assert!(!analyzed.explain_contract);
    assert_eq!(
        analyzed.canonical(),
        "FROM record:document AT VALID 100 KNOWN HEAD PROJECT id EXPLAIN ANALYZE"
    );

    let mut invalid = analyzed;
    invalid.explain_contract = true;
    assert!(invalid.validate().is_err());
}

#[test]
fn match_is_a_typed_canonical_comparison() {
    let query = parse(
        "FROM record:document AT VALID 100 KNOWN HEAD WHERE title match \"Frontier AI\" PROJECT title",
    )
    .unwrap();
    assert_eq!(query.filters[0].comparison, ComparisonOperator::Match);
    assert_eq!(
        query.canonical(),
        "FROM record:document AT VALID 100 KNOWN HEAD WHERE title MATCH \"Frontier AI\" PROJECT title"
    );
}

#[test]
fn match_all_and_match_any_name_which_documents_a_ranking_admits() {
    let prefix = "FROM record:document AT VALID 100 KNOWN HEAD WHERE title";
    let all = parse(&format!("{prefix} match all \"Frontier AI\" PROJECT title")).unwrap();
    assert_eq!(all.filters[0].comparison, ComparisonOperator::MatchAll);
    assert_eq!(
        all.canonical(),
        format!("{prefix} MATCH ALL \"Frontier AI\" PROJECT title")
    );
    assert_eq!(parse(&all.canonical()).unwrap(), all);
    // ANY is the plain MATCH, and its canonical text drops the word.
    let any = parse(&format!("{prefix} MATCH ANY $q PROJECT title")).unwrap();
    assert_eq!(any.filters[0].comparison, ComparisonOperator::Match);
    assert_eq!(any.canonical(), format!("{prefix} MATCH $q PROJECT title"));
    // MATCH ALL keeps MATCH's place: a top-level AND condition only.
    assert!(parse(&format!(
        "{prefix} MATCH ALL \"a b\" OR title = \"c\" PROJECT title"
    ))
    .is_err());
}

#[test]
fn nearest_is_a_canonical_ranking_over_a_vector_source() {
    let query = parse(
        "FROM vector:chunk AT VALID 1 KNOWN HEAD WHERE lang = \"en\" nearest to $q metric euclidean PROJECT id LIMIT 5",
    )
    .unwrap();
    let nearest = query.nearest.as_ref().unwrap();
    assert_eq!(nearest.to, NearestTarget::Parameter("q".into()));
    assert_eq!(nearest.metric, VectorMetric::Euclidean);
    assert_eq!(
        query.canonical(),
        "FROM vector:chunk AT VALID 1 KNOWN HEAD WHERE lang = \"en\" NEAREST TO $q METRIC EUCLIDEAN PROJECT id LIMIT 5"
    );
    // COSINE is the default and is written out, so both spellings are one query.
    let default =
        parse("FROM vector:chunk AT VALID 1 KNOWN HEAD NEAREST TO chunk:c1 LIMIT 3").unwrap();
    assert_eq!(
        default.canonical(),
        "FROM vector:chunk AT VALID 1 KNOWN HEAD NEAREST TO chunk:c1 METRIC COSINE PROJECT * LIMIT 3"
    );
    assert_eq!(parse(&default.canonical()).unwrap(), default);
    for source in [
        "FROM record:chunk AT VALID 1 KNOWN HEAD NEAREST TO $q LIMIT 3",
        "FROM vector:chunk AT VALID 1 KNOWN HEAD NEAREST TO $q",
        "FROM vector:chunk AT VALID 1 KNOWN HEAD NEAREST TO other:c1 LIMIT 3",
        "FROM vector:chunk AT VALID 1 KNOWN HEAD NEAREST $q LIMIT 3",
        "FROM vector:chunk AT VALID 1 KNOWN HEAD NEAREST TO $q METRIC LIMIT 3",
    ] {
        assert!(parse(source).is_err(), "{source} was accepted");
    }
}

#[test]
fn fuse_makes_nearest_a_hybrid_ranking_and_refuses_every_other_text_rule() {
    let query = parse(
        "FROM vector:chunk AT VALID 1 KNOWN HEAD WHERE lang = \"en\" NEAREST TO $q fuse text match all $words rrf 20 LIMIT 5",
    )
    .unwrap();
    let fuse = query.nearest.as_ref().unwrap().fuse.as_ref().unwrap();
    assert_eq!(fuse.text.field, "text");
    assert_eq!(fuse.text.comparison, ComparisonOperator::MatchAll);
    assert_eq!(fuse.text.value, ValueExpr::Parameter("words".into()));
    assert_eq!(fuse.rank_constant, 20);
    assert_eq!(
        query.canonical(),
        "FROM vector:chunk AT VALID 1 KNOWN HEAD WHERE lang = \"en\" NEAREST TO $q METRIC COSINE FUSE text MATCH ALL $words RRF 20 PROJECT * LIMIT 5"
    );
    assert_eq!(parse(&query.canonical()).unwrap(), query);
    // RRF 60 is the default and is written out.
    let default = parse(
        "FROM vector:chunk AT VALID 1 KNOWN HEAD NEAREST TO $q METRIC DOT FUSE text MATCH \"parser\" LIMIT 3",
    )
    .unwrap();
    assert!(default
        .canonical()
        .contains("NEAREST TO $q METRIC DOT FUSE text MATCH \"parser\" RRF 60 PROJECT"));
    for source in [
        // FUSE ranks by words; any other comparison is a WHERE filter.
        "FROM vector:chunk AT VALID 1 KNOWN HEAD NEAREST TO $q FUSE text = \"parser\" LIMIT 3",
        "FROM vector:chunk AT VALID 1 KNOWN HEAD NEAREST TO $q FUSE MATCH \"parser\" LIMIT 3",
        "FROM vector:chunk AT VALID 1 KNOWN HEAD NEAREST TO $q FUSE text MATCH LIMIT 3",
        "FROM vector:chunk AT VALID 1 KNOWN HEAD NEAREST TO $q FUSE text MATCH \"parser\" RRF 0 LIMIT 3",
        "FROM vector:chunk AT VALID 1 KNOWN HEAD NEAREST TO $q FUSE text MATCH \"parser\" RRF 10001 LIMIT 3",
        "FROM vector:chunk AT VALID 1 KNOWN HEAD NEAREST TO $q FUSE text MATCH \"parser\" RRF k LIMIT 3",
        // A MATCH in WHERE filters; it does not also join the fusion.
        "FROM vector:chunk AT VALID 1 KNOWN HEAD WHERE text MATCH \"parser\" NEAREST TO $q LIMIT 3",
        "FROM vector:chunk AT VALID 1 KNOWN HEAD WHERE text MATCH \"parser\" NEAREST TO $q FUSE text MATCH \"lexer\" LIMIT 3",
        // FUSE belongs to NEAREST.
        "FROM vector:chunk AT VALID 1 KNOWN HEAD FUSE text MATCH \"parser\" LIMIT 3",
    ] {
        assert!(parse(source).is_err(), "{source} was accepted");
    }
}

#[test]
fn typed_sdk_and_text_construct_the_same_ast() {
    let mut typed = Query::new(
        Source::Record {
            kind: RuntimeType::new("document").unwrap(),
        },
        TemporalSelector {
            valid_at: TimeExpr::Parameter("when".into()),
            known_at: CursorExpr::Head,
        },
    );
    typed.filters.push(Filter {
        field: "status".into(),
        comparison: ComparisonOperator::Equal,
        value: ValueExpr::Literal(RuntimeValue::String("open".into())),
    });
    typed.projection = Projection::Fields(vec!["id".into(), "status".into()]);
    typed.limit = Some(10);
    typed.explain_contract = true;

    let parsed = parse(
        "FROM record:document AT VALID $when KNOWN HEAD WHERE status = \"open\" PROJECT id, status LIMIT 10 EXPLAIN CONTRACT",
    )
    .unwrap();
    assert_eq!(parsed, typed);
}

#[test]
fn malformed_or_ambiguous_queries_fail_with_offsets() {
    for source in [
        "",
        "FROM record:doc",
        "FROM unknown:doc AT VALID 1 KNOWN HEAD PROJECT *",
        "FROM record:doc AT VALID latest KNOWN HEAD PROJECT *",
        "FROM record:doc AT VALID 1 KNOWN HEAD WHERE status open PROJECT *",
        "FROM record:doc AT VALID 1 KNOWN HEAD WHERE status ! \"open\" PROJECT *",
        "FROM record:doc AT VALID 1 KNOWN HEAD PROJECT id,",
        "FROM record:doc AT VALID 1 KNOWN HEAD PROJECT * LIMIT 0",
        "FROM record:doc AT VALID 1 KNOWN HEAD PROJECT * EXPLAIN",
        "FROM record:doc AT VALID 1 KNOWN HEAD PROJECT * GARBAGE",
        "FROM traverse:edge START node:a DIRECTION SIDEWAYS DEPTH 2 AT VALID 1 KNOWN HEAD PROJECT *",
        "FROM traverse:edge START node:a DIRECTION BOTH DEPTH 0 AT VALID 1 KNOWN HEAD PROJECT *",
        "FROM traverse:edge START node:a DIRECTION BOTH DEPTH 33 AT VALID 1 KNOWN HEAD PROJECT *",
        "FROM record:doc JOIN relation:edge id = from_id AT VALID 1 KNOWN HEAD PROJECT *",
        "FROM record:doc JOIN relation:edge ON missing AT VALID 1 KNOWN HEAD PROJECT *",
    ] {
        let error = parse(source).expect_err(source);
        assert!(!error.message.is_empty());
        assert!(error.offset <= source.len());
    }
}

#[test]
fn transaction_programs_are_bounded_canonical_and_have_one_disposition() {
    let committed = parse_transaction_program(
        " begin ; mutate $schema ; MUTATE $document ; mutate $edge ; commit; ",
    )
    .unwrap();
    assert_eq!(committed.disposition, TransactionDisposition::Commit);
    assert_eq!(
        committed.canonical(),
        "BEGIN; MUTATE $schema; MUTATE $document; MUTATE $edge; COMMIT;"
    );
    assert_eq!(
        parse_transaction_program(&committed.canonical()).unwrap(),
        committed
    );

    let canceled = parse_transaction_program("BEGIN; MUTATE $document; CANCEL;").unwrap();
    assert_eq!(canceled.disposition, TransactionDisposition::Cancel);
    for invalid in [
        "MUTATE $document; COMMIT;",
        "BEGIN; COMMIT;",
        "BEGIN; MUTATE document; COMMIT;",
        "BEGIN; MUTATE $document; MUTATE $document; COMMIT;",
        "BEGIN; MUTATE $document; ROLLBACK;",
        "BEGIN;; MUTATE $document; COMMIT;",
    ] {
        assert!(parse_transaction_program(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn strings_preserve_unicode_and_supported_escapes() {
    let query = parse(
        "FROM record:doc AT VALID 1 KNOWN HEAD WHERE title = \"RRD \\\"α\\\"\\nline\" PROJECT title",
    )
    .unwrap();
    assert_eq!(parse(&query.canonical()).unwrap(), query);
}

#[test]
fn deterministic_mutation_corpus_never_panics() {
    let seed = "FROM record:document AT VALID 100 KNOWN HEAD WHERE status = \"open\" PROJECT id, status LIMIT 10 EXPLAIN CONTRACT";
    let alphabet = [' ', ':', ',', '=', '*', '$', '\"', '\\', 'α', '\0'];
    for index in 0..4096usize {
        let mut candidate = seed.to_owned();
        let boundary = candidate
            .char_indices()
            .nth(index % candidate.chars().count())
            .map_or(candidate.len(), |(offset, _)| offset);
        candidate.insert(boundary, alphabet[index % alphabet.len()]);
        let _ = parse(&candidate);
    }
}

#[test]
fn schema_statements_parse_canonically_and_lower_into_one_revision() {
    let program = parse_transaction_program(
        "begin; table prompt document ( text string required unique , score decimal ); \
         TABLE caused graph_relation FROM prompt TO prompt|answer (weight decimal) UNIQUE PAIR MAX OUT 1 MAX IN 3; \
         TABLE answer relational (body string required) OPEN; MUTATE $first; COMMIT;",
    )
    .unwrap();
    assert_eq!(
        program.canonical(),
        "BEGIN; TABLE prompt document (text string REQUIRED UNIQUE, score decimal); \
         TABLE caused graph_relation FROM prompt TO answer|prompt (weight decimal) UNIQUE PAIR MAX OUT 1 MAX IN 3; \
         TABLE answer relational (body string REQUIRED) OPEN; MUTATE $first; COMMIT;"
    );
    assert_eq!(
        parse_transaction_program(&program.canonical()).unwrap(),
        program
    );

    let first = rrflow_ql::schema_revision(&program.schema, None).unwrap();
    assert_eq!(first.revision, 1);
    let kind = |name: &str| rrflow_core::RuntimeType::new(name).unwrap();
    let prompt = &first.records[&kind("prompt")];
    assert!(prompt.properties["text"].required);
    assert!(!prompt.properties["score"].required);
    assert_eq!(
        prompt.unique_properties,
        std::collections::BTreeSet::from(["text".to_owned()])
    );
    assert!(!prompt.allow_additional_properties);
    assert!(first.records[&kind("answer")].allow_additional_properties);
    let caused = &first.relations[&kind("caused")];
    assert!(caused.unique_pair);
    assert_eq!(
        (caused.max_outgoing, caused.max_incoming),
        (Some(1), Some(3))
    );
    assert_eq!(caused.to.len(), 2);

    let dropped = parse_transaction_program("BEGIN; DROP TABLE caused; COMMIT;").unwrap();
    assert!(dropped.mutation_bindings.is_empty());
    let second = rrflow_ql::schema_revision(&dropped.schema, Some(&first)).unwrap();
    assert_eq!(second.revision, 2);
    assert_eq!(second.migration, "DROP TABLE caused");
    assert!(!second.tables.contains_key(&kind("caused")));
    assert!(!second.relations.contains_key(&kind("caused")));
    assert!(rrflow_ql::schema_revision(&dropped.schema, Some(&second)).is_err());

    for invalid in [
        "BEGIN; TABLE prompt spreadsheet (text string); COMMIT;",
        "BEGIN; TABLE prompt document (text text); COMMIT;",
        "BEGIN; TABLE prompt document (text string, text string); COMMIT;",
        "BEGIN; TABLE prompt document (text string; COMMIT;",
        "BEGIN; TABLE caused graph_relation (weight decimal); COMMIT;",
        "BEGIN; TABLE caused graph_relation FROM prompt TO prompt (weight decimal UNIQUE); COMMIT;",
        "BEGIN; TABLE caused graph_relation FROM prompt TO prompt MAX OUT 0; COMMIT;",
        "BEGIN; TABLE prompt document UNIQUE PAIR; COMMIT;",
        "BEGIN; MUTATE $first; TABLE prompt document; COMMIT;",
        "BEGIN; DROP prompt; COMMIT;",
    ] {
        assert!(parse_transaction_program(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn a_join_walks_from_each_left_record_and_refuses_every_other_pairing() {
    let text = "FROM record:person JOIN traverse:knows START EACH person DIRECTION OUTGOING DEPTH 2 ON id = start_id AT VALID 1 KNOWN HEAD PROJECT left.id, right.node_id";
    let query = parse(text).unwrap();
    let join = query.join.as_ref().expect("join");
    let Source::Traversal {
        start: WalkStart::Each { each },
        ..
    } = &join.source
    else {
        panic!("expected a walk from each person")
    };
    assert_eq!(each.as_str(), "person");
    assert_eq!(query.canonical(), text);
    assert_eq!(parse(&query.canonical()).unwrap(), query);
    let json = serde_json::to_string(&query).unwrap();
    assert_eq!(serde_json::from_str::<Query>(&json).unwrap(), query);
    // A record type named `each` still starts at one record.
    let named = parse("FROM traverse:knows START each:ann DIRECTION OUTGOING DEPTH 1 AT VALID 1 KNOWN HEAD PROJECT node_id").unwrap();
    let Source::Traversal {
        start: WalkStart::One(start),
        ..
    } = &named.source
    else {
        panic!("expected a walk from one record")
    };
    assert_eq!((start.kind.as_str(), start.id.as_str()), ("each", "ann"));
    // A pattern walks from each record the same way.
    let pattern = "FROM record:person JOIN pattern START EACH person STEP works_at OUTGOING STEP located_in OUTGOING ON id = start_id AT VALID 1 KNOWN HEAD PROJECT left.id, right.node_id";
    let query = parse(pattern).unwrap();
    assert!(matches!(
        &query.join.as_ref().expect("join").source,
        Source::Pattern {
            start: WalkStart::Each { .. },
            ..
        }
    ));
    assert_eq!(query.canonical(), pattern);
    assert_eq!(parse(&query.canonical()).unwrap(), query);
    for invalid in [
        "FROM pattern START EACH person STEP works_at OUTGOING AT VALID 1 KNOWN HEAD PROJECT node_id",
        "FROM record:person JOIN pattern START EACH person STEP works_at OUTGOING ON id = node_id AT VALID 1 KNOWN HEAD PROJECT left.id",
        // EACH has no left rows outside a join.
        "FROM traverse:knows START EACH person DIRECTION OUTGOING DEPTH 2 AT VALID 1 KNOWN HEAD PROJECT node_id",
        // The left side must read the type the walks start from.
        "FROM record:company JOIN traverse:knows START EACH person DIRECTION OUTGOING DEPTH 2 ON id = start_id AT VALID 1 KNOWN HEAD PROJECT left.id",
        "FROM relation:knows JOIN traverse:knows START EACH person DIRECTION OUTGOING DEPTH 2 ON id = start_id AT VALID 1 KNOWN HEAD PROJECT left.id",
        // Only ON id = start_id pairs a record with its own walk.
        "FROM record:person JOIN traverse:knows START EACH person DIRECTION OUTGOING DEPTH 2 ON id = node_id AT VALID 1 KNOWN HEAD PROJECT left.id",
        "FROM record:person JOIN traverse:knows START EACH person DIRECTION OUTGOING DEPTH 2 ON name = start_id AT VALID 1 KNOWN HEAD PROJECT left.id",
        // A shortest-path search names one start.
        "FROM record:person JOIN traverse:knows START EACH person TO person:bo DIRECTION OUTGOING DEPTH 2 ON id = start_id AT VALID 1 KNOWN HEAD PROJECT left.id",
    ] {
        assert!(parse(invalid).is_err(), "{invalid}");
    }
}

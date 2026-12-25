use super::value::{encode, hex, type_named, unhex};
use super::*;
use crate::profile::Parameter;

fn parameter(type_name: &str, value: Option<&str>, hexadecimal: Option<&str>) -> Parameter {
    Parameter {
        type_name: type_name.into(),
        value: value.map(str::to_owned),
        hex: hexadecimal.map(str::to_owned),
    }
}

fn encoded(type_name: &str, value: &str) -> String {
    hex(&encode(&parameter(type_name, Some(value), None))
        .expect("encodes")
        .0
        .expect("not null"))
}

#[test]
fn parameters_take_the_binary_form_of_their_type() {
    assert_eq!(encoded("int2", "-7"), "fff9");
    assert_eq!(encoded("int4", "2147483647"), "7fffffff");
    assert_eq!(encoded("int8", "-9223372036854775808"), "8000000000000000");
    assert_eq!(encoded("float8", "0.1"), "3fb999999999999a");
    assert_eq!(encoded("bool", "true"), "01");
    assert_eq!(encoded("text", "héllo"), "68c3a96c6c6f");
    assert_eq!(encoded("jsonb", "{}"), "017b7d");
    assert_eq!(encoded("bytea", "00ff10"), "00ff10");
    assert_eq!(
        encoded("uuid", "123e4567-e89b-12d3-a456-426614174000"),
        "123e4567e89b12d3a456426614174000"
    );
}

#[test]
fn a_parameter_without_a_value_is_null_and_hexadecimal_is_sent_as_given() {
    assert!(encode(&parameter("int4", None, None))
        .expect("encodes")
        .0
        .is_none());
    let raw = encode(&parameter("timestamptz", None, Some("0001"))).expect("encodes");
    assert_eq!(raw.0, Some(vec![0, 1]));
}

#[test]
fn a_value_the_harness_cannot_encode_is_refused_not_guessed() {
    assert!(encode(&parameter("int4", Some("forty"), None)).is_err());
    assert!(encode(&parameter("int2", Some("70000"), None)).is_err());
    assert!(encode(&parameter("uuid", Some("123"), None)).is_err());
    let refused = encode(&parameter("numeric", Some("1.5"), None)).unwrap_err();
    assert!(
        refused.to_string().contains("must be given in hexadecimal"),
        "{refused}"
    );
    assert!(unhex("0g").is_err());
    assert!(unhex("abc").is_err());
    assert!(type_named("money").is_err());
}

#[test]
fn a_case_runs_in_a_database_named_for_it() {
    let case: Case =
        toml::from_str("id = 'PG1-TYPE-SEMANTICS-007'\ncell = 'c'\ntitle = 't'\nneeds = ['x']")
            .expect("a case");
    assert_eq!(database_name(&case), "c_pg1_type_semantics_007");
}

#[test]
fn nothing_listening_is_no_listener_not_a_failure_of_the_harness() {
    // A port nothing listens on: bind one, read its number, and close it.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .expect("a port")
        .local_addr()
        .expect("its address")
        .port();
    let target: Target = toml::from_str(&format!(
        "name = 't'\nhost = '127.0.0.1'\nport = {port}\nuser = 'u'\npassword = 'p'\nmaintenance_database = 'd'\nprovision = 'create_database'"
    ))
    .expect("a target");
    let case: Case =
        toml::from_str("id = 'P1-A-001'\ncell = 'c'\ntitle = 't'\nstep = [{ sql = 'SELECT 1' }]")
            .expect("a case");
    assert!(matches!(
        run_case(&target, &case),
        Ok(CaseRun::NoListener(_))
    ));
}

#[test]
fn a_server_that_speaks_another_protocol_is_no_listener() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let server = std::thread::spawn(move || {
        use std::io::{Read, Write};
        let (mut stream, _) = listener.accept().expect("a client");
        let mut startup = [0u8; 64];
        let _ = stream.read(&mut startup);
        let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\ncontent-length: 0\r\n\r\n");
    });
    let target: Target = toml::from_str(&format!(
        "name = 't'\nhost = '127.0.0.1'\nport = {port}\nuser = 'u'\npassword = 'p'\nmaintenance_database = 'd'\nprovision = 'create_database'"
    ))
    .expect("a target");
    let case: Case =
        toml::from_str("id = 'P1-A-001'\ncell = 'c'\ntitle = 't'\nstep = [{ sql = 'SELECT 1' }]")
            .expect("a case");
    assert!(matches!(
        run_case(&target, &case),
        Ok(CaseRun::NoListener(_))
    ));
    server.join().expect("the server thread");
}

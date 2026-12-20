fn main() {
    let document =
        serde_json::to_string_pretty(&rrflow_ds_operator::crd_document()).expect("CRD serializes");
    println!("{document}");
}

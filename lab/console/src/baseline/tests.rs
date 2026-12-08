use super::*;

const BUNDLED: &str =
    include_str!("../../../../rrd/engine/assets/install/default-engram-configuration-v3.toml");

#[test]
fn every_baseline_applies_to_the_bundled_configuration() {
    for baseline in &CONFIGURATIONS {
        let text = configuration_text(BUNDLED, baseline).unwrap();
        for (key, value) in baseline.overrides {
            assert!(
                text.contains(&format!("\n{key} = {value}\n")),
                "{} sets {key}",
                baseline.name
            );
        }
        assert_eq!(
            text.contains("[storage.cold_history]"),
            baseline.cold_history,
            "{}",
            baseline.name
        );
        assert!(text.contains("[query]"), "{} keeps the rest", baseline.name);
    }
}

#[test]
fn the_shipped_baseline_is_the_bundled_file_unchanged() {
    let text = configuration_text(BUNDLED, find("shipped").unwrap()).unwrap();
    assert_eq!(text.trim_end(), BUNDLED.trim_end());
}

#[test]
fn an_unknown_setting_is_refused_not_added() {
    let baseline = Baseline {
        name: "x",
        purpose: "",
        overrides: &[("no_such_key", "1")],
        cold_history: true,
    };
    assert!(configuration_text(BUNDLED, &baseline).is_err());
    assert!(find("nope").is_err());
}

use super::*;

#[test]
fn nearest_rank_percentiles_pick_a_real_sample() {
    let samples: Vec<u64> = (1..=100).collect();
    assert_eq!(percentile(&samples, 50), 50);
    assert_eq!(percentile(&samples, 95), 95);
    assert_eq!(percentile(&samples, 99), 99);
    assert_eq!(percentile(&[7], 99), 7);
    assert_eq!(percentile(&[], 50), 0);
}

#[test]
fn a_failed_call_is_not_a_sample() {
    let mut recorder = Recorder::default();
    recorder.time(3, || Ok::<_, ()>(())).unwrap();
    recorder.time(5, || Err::<(), _>(())).unwrap_err();
    let measurement = recorder.finish("x");
    assert_eq!((measurement.count, measurement.items), (1, 3));
}

use super::*;

#[test]
fn repeated_text_is_a_dictionary_and_the_bytes_are_frozen() {
    let values = [
        Some("record"),
        Some("claim"),
        Some("record"),
        Some("record"),
    ];
    let page = text_page(&values);
    assert_eq!(
        page,
        [
            &[DICTIONARY, 0, 2, 6, 5][..],
            b"recordclaim",
            &[0, 1, 0, 0][..]
        ]
        .concat()
    );
    let read = read_text(&page, 4).unwrap();
    assert_eq!(
        read.iter().map(Option::as_deref).collect::<Vec<_>>(),
        values
    );
}

#[test]
fn distinct_text_is_plain_and_absent_values_take_a_bitmap() {
    let values = [Some("a"), None, Some("bc")];
    let page = text_page(&values);
    assert_eq!(page, [&[PLAIN, 1, 0b101, 1, 2][..], b"abc"].concat());
    let read = read_text(&page, 3).unwrap();
    assert_eq!(
        read.iter().map(Option::as_deref).collect::<Vec<_>>(),
        values
    );
    assert_eq!(read_text(&text_page(&[]), 0).unwrap(), Vec::new());
    assert_eq!(read_text(&text_page(&[None]), 1).unwrap(), vec![None]);
}

#[test]
fn rising_numbers_are_deltas_and_wide_numbers_are_plain() {
    let rising = [Some(1_000_000), Some(1_000_001), Some(1_000_003)];
    let page = unsigned_page(&rising);
    assert_eq!(page, [DELTA, 0, 0xc0, 0x84, 0x3d, 2, 4]);
    assert_eq!(read_unsigned(&page, 3).unwrap(), rising);

    let wide = [Some(u64::MAX), Some(0), None, Some(u64::MAX / 2)];
    let page = unsigned_page(&wide);
    assert_eq!(read_unsigned(&page, 4).unwrap(), wide);
    assert_eq!(read_unsigned(&unsigned_page(&[]), 0).unwrap(), Vec::new());
}

#[test]
fn a_damaged_page_is_refused() {
    let page = text_page(&[Some("record"), Some("claim"), Some("record")]);
    // Every shorter page, and a page with a byte after its values.
    for length in 0..page.len() {
        assert!(read_text(&page[..length], 3).is_err(), "length {length}");
    }
    assert!(read_text(&[&page[..], &[0][..]].concat(), 3).is_err());
    // An unknown encoding, an unknown validity marker, a reference past the
    // dictionary, text that is not UTF-8, and a bitmap that marks no absence.
    assert!(read_text(&[9, 0], 0).is_err());
    assert!(read_text(&[PLAIN, 2], 0).is_err());
    assert!(read_text(&[DICTIONARY, 0, 1, 1, b'a', 1], 1).is_err());
    assert!(read_text(&[PLAIN, 0, 1, 0xff], 1).is_err());
    assert!(read_text(&[PLAIN, 1, 0b1, 1, b'a'], 1).is_err());
    assert!(read_text(&[PLAIN, 1, 0b10, 0], 1).is_err());

    let numbers = unsigned_page(&[Some(7), Some(9)]);
    for length in 0..numbers.len() {
        assert!(read_unsigned(&numbers[..length], 2).is_err());
    }
    assert!(read_unsigned(&[DICTIONARY, 0], 0).is_err());
    // A number longer than 64 bits.
    assert!(read_unsigned(&[&[DELTA, 0][..], &[0xff; 10][..]].concat(), 1).is_err());
}

#[test]
fn a_file_that_is_not_this_format_is_refused() {
    assert!(open(b"").is_err());
    assert!(
        open(b"PAR1 a Parquet file is not an rrflowCLD file at all, whatever its length PAR1")
            .is_err()
    );
    let footer = b"{}";
    let mut file = HEAD.to_vec();
    file.extend_from_slice(footer);
    file.extend_from_slice(&(footer.len() as u64).to_le_bytes());
    file.extend_from_slice(&sha256(footer));
    file.extend_from_slice(TAIL);
    // The frame is whole, so the footer's content is what is refused.
    assert!(open(&file).unwrap_err().to_string().contains("footer"));
    // A footer length past the start of the file.
    let mut long = file.clone();
    let at = long.len() - TRAILER_BYTES;
    long[at..at + 8].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(open(&long).is_err());
    // A footer that differs from its digest.
    let mut changed = file;
    changed[HEAD.len()] = b'[';
    assert!(open(&changed).unwrap_err().to_string().contains("digest"));
}

#[test]
fn zigzag_round_trips_the_extremes() {
    for value in [0, 1, -1, i64::MAX, i64::MIN] {
        assert_eq!(unzigzag(zigzag(value)), value);
    }
}

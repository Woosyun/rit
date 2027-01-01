use rit_database::ObjectId;

#[test]
fn hex_roundtrip_accepts_lowercase_and_uppercase() {
    let hex = "0123456789abcdef0123456789abcdef01234567";
    let oid = ObjectId::try_from(hex).unwrap();
    assert_eq!(oid.to_string(), hex);

    let upper = hex.to_ascii_uppercase();
    let oid_upper = ObjectId::try_from(upper.as_str()).unwrap();
    assert_eq!(oid_upper, oid);
}

#[test]
fn raw_bytes_and_slice_conversions() {
    let raw = [0xab_u8; 20];
    let from_array = ObjectId::from(raw);
    let from_slice = ObjectId::try_from(raw.as_slice()).unwrap();

    assert_eq!(from_array, from_slice);
    assert_eq!(from_array.as_ref(), &raw);

    assert!(ObjectId::try_from([].as_slice()).is_err());
    assert!(ObjectId::try_from([0u8; 19].as_slice()).is_err());
    assert!(ObjectId::try_from([0u8; 21].as_slice()).is_err());
}

#[test]
fn rejects_invalid_hex_strings_without_panicking() {
    let invalid = [
        "".to_string(),
        "0".repeat(39),
        "0".repeat(41),
        format!("{}g", "0".repeat(39)),
        format!("{} ", "0".repeat(39)),
        // 20 two-byte UTF-8 characters == 40 bytes, 20 chars: must return Err, not panic.
        "é".repeat(20),
        // U+0130 ('İ') has low byte 0x30 ('0') and 2 UTF-8 bytes (40 bytes total).
        "\u{0130}".repeat(20),
    ];

    for bad in &invalid {
        assert!(
            ObjectId::try_from(bad.as_str()).is_err(),
            "ObjectId::try_from should reject {bad:?}"
        );
    }
}

#[test]
fn ordering_matches_unsigned_byte_lexicographical_order() {
    let low = ObjectId::from([0x00; 20]);
    let mid = ObjectId::from([0x7f; 20]);
    let high = ObjectId::from([0xff; 20]);

    assert!(low < mid);
    assert!(mid < high);
}

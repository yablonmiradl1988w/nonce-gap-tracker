use std::io::Cursor;

use nonce_gap_tracker::{analyze, parse_record, read_records, TxRecord};

#[test]
fn parses_decimal_nonce() {
    let record = parse_record(r#"{"address":"0xAbC","nonce":12}"#).unwrap();
    assert_eq!(record.address, "0xabc");
    assert_eq!(record.nonce, 12);
}

#[test]
fn parses_quoted_hex_nonce() {
    let record = parse_record(r#"{"address":"0xabc","nonce":"0x10"}"#).unwrap();
    assert_eq!(record.nonce, 16);
}

#[test]
fn detects_gaps_and_duplicates() {
    let records = vec![
        TxRecord { address: "0xabc".into(), nonce: 5 },
        TxRecord { address: "0xabc".into(), nonce: 6 },
        TxRecord { address: "0xabc".into(), nonce: 8 },
        TxRecord { address: "0xabc".into(), nonce: 8 },
        TxRecord { address: "0xabc".into(), nonce: 10 },
        TxRecord { address: "0xdef".into(), nonce: 1 },
    ];
    let report = analyze(&records, "0xABC");
    assert_eq!(report.seen, vec![5, 6, 8, 10]);
    assert_eq!(report.missing, vec![7, 9]);
    assert_eq!(report.duplicates, vec![8]);
    assert!(!report.is_contiguous());
}

#[test]
fn contiguous_range_has_no_gaps() {
    let records = (1..=4)
        .map(|nonce| TxRecord { address: "0xabc".into(), nonce })
        .collect::<Vec<_>>();
    let report = analyze(&records, "0xabc");
    assert!(report.is_contiguous());
    assert_eq!(report.min_nonce, Some(1));
    assert_eq!(report.max_nonce, Some(4));
}

#[test]
fn empty_account_is_reported_as_empty() {
    let report = analyze(&[], "0xabc");
    assert_eq!(report.min_nonce, None);
    assert_eq!(report.max_nonce, None);
    assert!(report.seen.is_empty());
}

#[test]
fn reads_jsonl_and_skips_blank_lines() {
    let input = r#"{"address":"0xabc","nonce":1}

{"address":"0xabc","nonce":2}
"#;
    let records = read_records(Cursor::new(input)).unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[1].nonce, 2);
}

#[test]
fn malformed_record_reports_line_number() {
    let input = r#"{"address":"0xabc","nonce":1}
not-json
"#;
    let error = read_records(Cursor::new(input)).unwrap_err();
    assert!(error.to_string().contains("line 2"));
}

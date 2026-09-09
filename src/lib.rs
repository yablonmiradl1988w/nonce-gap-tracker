use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, BufRead};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxRecord {
    pub address: String,
    pub nonce: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    Malformed,
    MissingAddress,
    MissingNonce,
    InvalidNonce,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Malformed => write!(f, "malformed JSON object"),
            ParseError::MissingAddress => write!(f, "missing address field"),
            ParseError::MissingNonce => write!(f, "missing nonce field"),
            ParseError::InvalidNonce => write!(f, "invalid nonce value"),
        }
    }
}

impl std::error::Error for ParseError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapReport {
    pub address: String,
    pub seen: Vec<u64>,
    pub missing: Vec<u64>,
    pub duplicates: Vec<u64>,
    pub min_nonce: Option<u64>,
    pub max_nonce: Option<u64>,
}

impl GapReport {
    pub fn is_contiguous(&self) -> bool {
        self.missing.is_empty() && self.duplicates.is_empty()
    }

    pub fn unique_count(&self) -> usize {
        self.seen.len()
    }
}

pub fn normalize_address(input: &str) -> Result<String, ParseError> {
    let trimmed = input.trim();
    if !trimmed.starts_with("0x") || trimmed.len() <= 2 {
        return Err(ParseError::MissingAddress);
    }
    if !trimmed[2..].chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(ParseError::MissingAddress);
    }
    Ok(trimmed.to_ascii_lowercase())
}

fn find_key(line: &str, key: &str) -> Option<usize> {
    let mut needle = String::new();
    needle.push('"');
    needle.push_str(key);
    needle.push('"');
    line.find(&needle).map(|index| index + needle.len())
}

fn skip_ws(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && (bytes[index] as char).is_whitespace() {
        index += 1;
    }
    index
}

fn parse_string_at(bytes: &[u8], mut index: usize) -> Option<(String, usize)> {
    index = skip_ws(bytes, index);
    if bytes.get(index) != Some(&b'"') {
        return None;
    }
    index += 1;
    let start = index;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => {
                let value = std::str::from_utf8(&bytes[start..index]).ok()?.to_string();
                return Some((value, index + 1));
            }
            b'\\' => return None,
            _ => index += 1,
        }
    }
    None
}

fn parse_nonce_text(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    if let Some(hex) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
        return u64::from_str_radix(hex, 16).ok();
    }
    trimmed.parse().ok()
}

fn parse_nonce_at(bytes: &[u8], mut index: usize) -> Option<u64> {
    index = skip_ws(bytes, index);
    if bytes.get(index) == Some(&b'"') {
        let (text, _) = parse_string_at(bytes, index)?;
        return parse_nonce_text(&text);
    }
    let start = index;
    while index < bytes.len() && (bytes[index] as char).is_ascii_digit() {
        index += 1;
    }
    if start == index {
        return None;
    }
    std::str::from_utf8(&bytes[start..index]).ok()?.parse().ok()
}

pub fn parse_record(line: &str) -> Result<TxRecord, ParseError> {
    let trimmed = line.trim();
    if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
        return Err(ParseError::Malformed);
    }
    let bytes = trimmed.as_bytes();
    let address_key = find_key(trimmed, "address").ok_or(ParseError::MissingAddress)?;
    let address_colon = trimmed[address_key..]
        .find(':')
        .map(|offset| address_key + offset)
        .ok_or(ParseError::Malformed)?;
    let (address, _) = parse_string_at(bytes, address_colon + 1).ok_or(ParseError::MissingAddress)?;
    let address = normalize_address(&address)?;
    let nonce_key = find_key(trimmed, "nonce").ok_or(ParseError::MissingNonce)?;
    let nonce_colon = trimmed[nonce_key..]
        .find(':')
        .map(|offset| nonce_key + offset)
        .ok_or(ParseError::Malformed)?;
    let nonce = parse_nonce_at(bytes, nonce_colon + 1).ok_or(ParseError::InvalidNonce)?;
    Ok(TxRecord { address, nonce })
}

pub fn read_records<R: BufRead>(reader: R) -> io::Result<Vec<TxRecord>> {
    let mut records = Vec::new();
    for (line_number, line) in reader.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let record = parse_record(&line).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("line {}: {}", line_number + 1, error),
            )
        })?;
        records.push(record);
    }
    Ok(records)
}

pub fn analyze(records: &[TxRecord], address: &str) -> GapReport {
    let normalized = normalize_address(address).unwrap_or_else(|_| address.trim().to_ascii_lowercase());
    let mut counts: BTreeMap<u64, usize> = BTreeMap::new();
    for record in records {
        if record.address == normalized {
            *counts.entry(record.nonce).or_insert(0) += 1;
        }
    }

    let seen: Vec<u64> = counts.keys().copied().collect();
    let duplicates: Vec<u64> = counts
        .iter()
        .filter_map(|(nonce, count)| if *count > 1 { Some(*nonce) } else { None })
        .collect();

    let mut missing = Vec::new();
    if let (Some(first), Some(last)) = (seen.first(), seen.last()) {
        let mut expected = *first;
        while expected < *last {
            if !counts.contains_key(&expected) {
                missing.push(expected);
            }
            expected += 1;
        }
    }

    GapReport {
        address: normalized,
        seen,
        missing,
        duplicates,
        min_nonce: counts.keys().next().copied(),
        max_nonce: counts.keys().next_back().copied(),
    }
}

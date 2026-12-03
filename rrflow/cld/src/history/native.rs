//! rrflowCLD's own history format, version 1.
//!
//! ```text
//! "RRCLD001"
//! pages: for each row group, one page for each column, in column order
//! footer: JSON; the read stamp, the interval, and for each group its rows,
//!         first and last cursor, and each page's place, size and SHA-256
//! footer length (u64, little endian) | SHA-256 of the footer | "RRCLDEND"
//! ```
//!
//! A page holds one column of one group: a value encoding, an optional
//! validity bitmap, then the values. Text is plain or dictionary encoded and
//! numbers are plain or delta encoded, whichever is smaller; the page is then
//! LZ4 compressed when that saves at least an eighth. A reader finds every
//! page from the footer, so it can read one group or one column alone.
use super::{
    rows::{checked_change, prepare},
    *,
};
use crate::{working_set_reservation, QueryRow};
use rrflow_core::{
    digest::{sha256, sha256_hex},
    RuntimeValue,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const HEAD: &[u8; 8] = b"RRCLD001";
const TAIL: &[u8; 8] = b"RRCLDEND";
/// Footer length, footer digest and the closing magic.
const TRAILER_BYTES: usize = 8 + 32 + TAIL.len();

const PLAIN: u8 = 0;
const DICTIONARY: u8 = 1;
const DELTA: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Unsigned,
}

/// The stored columns, in page order. The row identity is derived from the cursor.
const COLUMNS: [(&str, Kind); 14] = [
    ("cursor", Kind::Unsigned),
    ("commit_ordinal", Kind::Unsigned),
    ("committed_at", Kind::Unsigned),
    ("valid_at", Kind::Unsigned),
    ("scope", Kind::Text),
    ("commit_id", Kind::Text),
    ("family", Kind::Text),
    ("kind", Kind::Text),
    ("record_id", Kind::Text),
    ("subject", Kind::Text),
    ("predicate", Kind::Text),
    ("change_digest", Kind::Text),
    ("previous_digest", Kind::Text),
    ("change_json", Kind::Text),
];

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Footer {
    version: u16,
    stamp: ReadStamp,
    after: u64,
    through: u64,
    rows: u64,
    rows_per_group: u64,
    /// Sum of every page's size before compression.
    raw_bytes: u64,
    columns: Vec<String>,
    groups: Vec<Group>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    rows: u64,
    first_cursor: u64,
    last_cursor: u64,
    pages: Vec<Page>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    offset: u64,
    length: u64,
    raw_length: u64,
    lz4: bool,
    sha256: String,
}

/// rrflowCLD's own format. It has no settings.
#[derive(Debug)]
pub struct RrflowHistory;

fn deadline(end: Instant) -> Result<()> {
    if Instant::now() >= end {
        return Err(Error::DeadlineExceeded(
            "rrflowCLD history deadline exceeded".into(),
        ));
    }
    Ok(())
}

fn invalid(detail: &str) -> Error {
    Error::Integrity(format!("invalid rrflowCLD history: {detail}"))
}

fn put_varint(output: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        output.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
    output.push(value as u8);
}

fn zigzag(value: i64) -> u64 {
    ((value << 1) ^ (value >> 63)) as u64
}

fn unzigzag(value: u64) -> i64 {
    ((value >> 1) as i64) ^ -((value & 1) as i64)
}

/// The page prefix: the value encoding, then the validity of each row.
fn page_prefix<T>(encoding: u8, values: &[Option<T>]) -> Vec<u8> {
    let mut page = vec![encoding];
    if values.iter().any(Option::is_none) {
        page.push(1);
        let mut bitmap = vec![0u8; values.len().div_ceil(8)];
        for (index, value) in values.iter().enumerate() {
            if value.is_some() {
                bitmap[index / 8] |= 1 << (index % 8);
            }
        }
        page.extend_from_slice(&bitmap);
    } else {
        page.push(0);
    }
    page
}

fn text_page(values: &[Option<&str>]) -> Vec<u8> {
    let present = || values.iter().flatten();
    let mut plain = page_prefix(PLAIN, values);
    for value in present() {
        put_varint(&mut plain, value.len() as u64);
    }
    for value in present() {
        plain.extend_from_slice(value.as_bytes());
    }

    let mut entries: Vec<&str> = Vec::new();
    let mut indexes: BTreeMap<&str, u64> = BTreeMap::new();
    let mut references = Vec::new();
    for value in present() {
        let next = entries.len() as u64;
        let index = *indexes.entry(value).or_insert_with(|| {
            entries.push(value);
            next
        });
        put_varint(&mut references, index);
    }
    let mut dictionary = page_prefix(DICTIONARY, values);
    put_varint(&mut dictionary, entries.len() as u64);
    for entry in &entries {
        put_varint(&mut dictionary, entry.len() as u64);
    }
    for entry in &entries {
        dictionary.extend_from_slice(entry.as_bytes());
    }
    dictionary.extend_from_slice(&references);

    if dictionary.len() < plain.len() {
        dictionary
    } else {
        plain
    }
}

fn unsigned_page(values: &[Option<u64>]) -> Vec<u8> {
    let mut plain = page_prefix(PLAIN, values);
    let mut delta = page_prefix(DELTA, values);
    let mut previous = None;
    for value in values.iter().flatten() {
        plain.extend_from_slice(&value.to_le_bytes());
        match previous {
            None => put_varint(&mut delta, *value),
            Some(before) => put_varint(&mut delta, zigzag(value.wrapping_sub(before) as i64)),
        }
        previous = Some(*value);
    }
    if delta.len() < plain.len() {
        delta
    } else {
        plain
    }
}

fn column_page(rows: &[QueryRow], name: &str, kind: Kind) -> Result<Vec<u8>> {
    let mismatch = || Error::Integrity(format!("cold history column {name} has another type"));
    match kind {
        Kind::Text => {
            let mut values = Vec::with_capacity(rows.len());
            for row in rows {
                values.push(match row.values.get(name) {
                    Some(RuntimeValue::String(value)) => Some(value.as_str()),
                    Some(RuntimeValue::Null) | None => None,
                    Some(_) => return Err(mismatch()),
                });
            }
            Ok(text_page(&values))
        }
        Kind::Unsigned => {
            let mut values = Vec::with_capacity(rows.len());
            for row in rows {
                values.push(match row.values.get(name) {
                    Some(RuntimeValue::Unsigned(value)) => Some(*value),
                    Some(RuntimeValue::Null) | None => None,
                    Some(_) => return Err(mismatch()),
                });
            }
            Ok(unsigned_page(&values))
        }
    }
}

fn row_cursor(row: &QueryRow) -> Result<u64> {
    match row.values.get("cursor") {
        Some(RuntimeValue::Unsigned(cursor)) => Ok(*cursor),
        _ => Err(Error::Integrity("cold history row has no cursor".into())),
    }
}

struct Input<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Input<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8]> {
        let end = self
            .at
            .checked_add(length)
            .filter(|end| *end <= self.bytes.len())
            .ok_or_else(|| invalid("a page ends inside a value"))?;
        let slice = &self.bytes[self.at..end];
        self.at = end;
        Ok(slice)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn varint(&mut self) -> Result<u64> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let byte = self.byte()?;
            if shift == 63 && byte > 1 {
                break;
            }
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(invalid("a number is longer than 64 bits"))
    }
    /// A length that the bytes still unread can hold.
    fn length(&mut self) -> Result<usize> {
        usize::try_from(self.varint()?)
            .ok()
            .filter(|length| *length <= self.bytes.len() - self.at)
            .ok_or_else(|| invalid("a length exceeds its page"))
    }
    fn text(&mut self, length: usize) -> Result<&'a str> {
        std::str::from_utf8(self.take(length)?).map_err(|_| invalid("text is not UTF-8"))
    }
    /// The encoding and which rows hold a value.
    fn prefix(&mut self, rows: usize) -> Result<(u8, Vec<bool>)> {
        let encoding = self.byte()?;
        let present = match self.byte()? {
            0 => vec![true; rows],
            1 => {
                let bitmap = self.take(rows.div_ceil(8))?;
                let present: Vec<bool> = (0..rows)
                    .map(|index| bitmap[index / 8] & (1 << (index % 8)) != 0)
                    .collect();
                let spare = bitmap.last().map_or(0, |last| {
                    if rows.is_multiple_of(8) {
                        0
                    } else {
                        last >> (rows % 8)
                    }
                });
                if present.iter().all(|value| *value) || spare != 0 {
                    return Err(invalid("a validity bitmap is not canonical"));
                }
                present
            }
            _ => return Err(invalid("an unknown validity marker")),
        };
        Ok((encoding, present))
    }
    fn finish(self) -> Result<()> {
        if self.at == self.bytes.len() {
            Ok(())
        } else {
            Err(invalid("a page has bytes after its values"))
        }
    }
}

fn read_text(page: &[u8], rows: usize) -> Result<Vec<Option<String>>> {
    let mut input = Input { bytes: page, at: 0 };
    let (encoding, present) = input.prefix(rows)?;
    let count = present.iter().filter(|value| **value).count();
    let mut values = Vec::with_capacity(count);
    match encoding {
        PLAIN => {
            let mut lengths = Vec::with_capacity(count);
            for _ in 0..count {
                lengths.push(input.length()?);
            }
            for length in lengths {
                values.push(input.text(length)?.to_owned());
            }
        }
        DICTIONARY => {
            let entries = input.length()?;
            if entries > count {
                return Err(invalid("a dictionary is larger than its column"));
            }
            let mut lengths = Vec::with_capacity(entries);
            for _ in 0..entries {
                lengths.push(input.length()?);
            }
            let mut dictionary = Vec::with_capacity(entries);
            for length in lengths {
                dictionary.push(input.text(length)?);
            }
            for _ in 0..count {
                let index = input.varint()?;
                let entry = usize::try_from(index)
                    .ok()
                    .and_then(|index| dictionary.get(index))
                    .ok_or_else(|| invalid("a dictionary reference is out of range"))?;
                values.push((*entry).to_owned());
            }
        }
        _ => return Err(invalid("an unknown text encoding")),
    }
    input.finish()?;
    let mut values = values.into_iter();
    Ok(present
        .into_iter()
        .map(|present| if present { values.next() } else { None })
        .collect())
}

fn read_unsigned(page: &[u8], rows: usize) -> Result<Vec<Option<u64>>> {
    let mut input = Input { bytes: page, at: 0 };
    let (encoding, present) = input.prefix(rows)?;
    let count = present.iter().filter(|value| **value).count();
    let mut values = Vec::with_capacity(count);
    match encoding {
        PLAIN => {
            for _ in 0..count {
                let bytes: [u8; 8] = input.take(8)?.try_into().expect("eight bytes");
                values.push(u64::from_le_bytes(bytes));
            }
        }
        DELTA => {
            let mut previous = None;
            for _ in 0..count {
                let raw = input.varint()?;
                let value = match previous {
                    None => raw,
                    Some(before) => u64::wrapping_add(before, unzigzag(raw) as u64),
                };
                values.push(value);
                previous = Some(value);
            }
        }
        _ => return Err(invalid("an unknown number encoding")),
    }
    input.finish()?;
    let mut values = values.into_iter();
    Ok(present
        .into_iter()
        .map(|present| if present { values.next() } else { None })
        .collect())
}

/// Checks the frame and returns the footer and where the pages end.
fn open(bytes: &[u8]) -> Result<(Footer, usize)> {
    if bytes.len() < HEAD.len() + TRAILER_BYTES
        || &bytes[..HEAD.len()] != HEAD
        || &bytes[bytes.len() - TAIL.len()..] != TAIL
    {
        return Err(invalid("not an rrflowCLD history file"));
    }
    let trailer = bytes.len() - TRAILER_BYTES;
    let length: [u8; 8] = bytes[trailer..trailer + 8].try_into().expect("eight bytes");
    let footer_start = usize::try_from(u64::from_le_bytes(length))
        .ok()
        .and_then(|length| trailer.checked_sub(length))
        .filter(|start| *start >= HEAD.len())
        .ok_or_else(|| invalid("the footer length exceeds the file"))?;
    let footer = &bytes[footer_start..trailer];
    if sha256(footer)[..] != bytes[trailer + 8..trailer + 40] {
        return Err(invalid("the footer digest does not match"));
    }
    let footer = serde_json::from_slice(footer)
        .map_err(|error| Error::Integrity(format!("invalid rrflowCLD history footer: {error}")))?;
    Ok((footer, footer_start))
}

impl ColdStorageBackend for RrflowHistory {
    fn format(&self) -> HistoryFormat {
        HistoryFormat::Rrflow
    }

    fn encode(
        &self,
        stamp: &ReadStamp,
        page: &RuntimeChangePage,
        limits: WriteLimits,
    ) -> Result<ColdHistoryPage> {
        deadline(limits.deadline)?;
        if limits.row_group_rows == 0
            || limits.max_columns < COLUMNS.len()
            || limits.max_rows == 0
            || limits.max_output_bytes == 0
        {
            return Err(Error::Budget("invalid rrflowCLD page limits".into()));
        }
        let prepared = prepare(stamp, page, limits)?;
        let cells = prepared
            .rows
            .len()
            .checked_mul(COLUMNS.len() + 1)
            .ok_or_else(|| Error::Budget("rrflowCLD page size overflow".into()))?;
        let reserve = working_set_reservation(
            prepared.input_bytes,
            cells,
            limits.max_output_bytes,
            COLUMNS.len() + 1,
        );
        if reserve.is_none_or(|bytes| bytes > limits.max_memory_bytes) {
            return Err(Error::Budget(
                "rrflowCLD page exceeds its memory reservation".into(),
            ));
        }
        let over_budget = || Error::Budget("rrflowCLD page exceeds its output budget".into());
        let mut output = Vec::new();
        output.extend_from_slice(HEAD);
        let mut groups = Vec::new();
        let mut raw_bytes = 0u64;
        for rows in prepared.rows.chunks(limits.row_group_rows) {
            let mut pages = Vec::with_capacity(COLUMNS.len());
            for (name, kind) in COLUMNS {
                deadline(limits.deadline)?;
                let raw = column_page(rows, name, kind)?;
                let compressed = lz4_flex::block::compress(&raw);
                let lz4 = compressed.len() + raw.len() / 8 <= raw.len();
                let stored = if lz4 { &compressed } else { &raw };
                if stored.len() > limits.max_output_bytes.saturating_sub(output.len()) {
                    return Err(over_budget());
                }
                pages.push(Page {
                    offset: output.len() as u64,
                    length: stored.len() as u64,
                    raw_length: raw.len() as u64,
                    lz4,
                    sha256: sha256_hex(stored),
                });
                raw_bytes += raw.len() as u64;
                output.extend_from_slice(stored);
            }
            groups.push(Group {
                rows: rows.len() as u64,
                first_cursor: row_cursor(&rows[0])?,
                last_cursor: row_cursor(&rows[rows.len() - 1])?,
                pages,
            });
        }
        let row_groups = groups.len();
        let footer = serde_json::to_vec(&Footer {
            version: COLD_HISTORY_FORMAT_VERSION,
            stamp: stamp.clone(),
            after: page.requested_after,
            through: page.through_cursor,
            rows: prepared.rows.len() as u64,
            rows_per_group: limits.row_group_rows as u64,
            raw_bytes,
            columns: COLUMNS.iter().map(|(name, _)| (*name).to_owned()).collect(),
            groups,
        })?;
        if footer.len() + TRAILER_BYTES > limits.max_output_bytes.saturating_sub(output.len()) {
            return Err(over_budget());
        }
        output.extend_from_slice(&footer);
        output.extend_from_slice(&(footer.len() as u64).to_le_bytes());
        output.extend_from_slice(&sha256(&footer));
        output.extend_from_slice(TAIL);
        deadline(limits.deadline)?;
        Ok(ColdHistoryPage {
            requested_after: page.requested_after,
            through_cursor: page.through_cursor,
            head_cursor: page.head_cursor,
            source_manifest: stamp.manifest_id.clone(),
            artifact: HistoryArtifact {
                bytes: output,
                row_groups,
            },
        })
    }

    fn decode(
        &self,
        bytes: Vec<u8>,
        expected: &ColdHistoryReadExpectation,
        limits: ColdHistoryReadLimits,
    ) -> std::result::Result<DecodedColdHistoryPage, ColdHistoryReadError> {
        admit(&bytes, expected, limits)?;
        let (footer, pages_end) = open(&bytes)?;
        if footer.version != COLD_HISTORY_FORMAT_VERSION
            || footer.stamp != expected.stamp
            || footer.after != expected.requested_after
            || footer.through != expected.through_cursor
            || footer.rows != expected.rows
            || footer.rows_per_group == 0
            || !footer
                .columns
                .iter()
                .map(String::as_str)
                .eq(COLUMNS.iter().map(|(name, _)| *name))
        {
            return Err(
                Error::Integrity("rrflowCLD generation differs from its receipt".into()).into(),
            );
        }
        let reservation = usize::try_from(footer.raw_bytes)
            .ok()
            .and_then(|raw| raw.checked_mul(8))
            .and_then(|raw| raw.checked_add(bytes.len()));
        if footer.raw_bytes > limits.max_decoded_bytes as u64
            || reservation.is_none_or(|bytes| bytes > limits.max_memory_bytes)
        {
            return Err(Error::Budget("rrflowCLD generation exceeds decode budget".into()).into());
        }
        // The pages fill the file from the opening magic to the footer, in
        // order, and the groups hold exactly the rows the footer declares.
        let mut next = HEAD.len() as u64;
        let mut rows = 0u64;
        let mut raw = 0u64;
        for (index, group) in footer.groups.iter().enumerate() {
            let last = index + 1 == footer.groups.len();
            if group.rows == 0
                || group.rows > footer.rows_per_group
                || (!last && group.rows != footer.rows_per_group)
                || group.pages.len() != COLUMNS.len()
            {
                return Err(invalid("a row group has the wrong shape").into());
            }
            rows = rows.saturating_add(group.rows);
            for page in &group.pages {
                if page.offset != next
                    || (!page.lz4 && page.length != page.raw_length)
                    || page.length > pages_end as u64 - next
                {
                    return Err(invalid("a page is out of place").into());
                }
                next += page.length;
                raw = raw.saturating_add(page.raw_length);
            }
        }
        if next != pages_end as u64 || rows != footer.rows || raw != footer.raw_bytes {
            return Err(invalid("the pages do not match the footer").into());
        }

        let total = usize::try_from(expected.rows)
            .map_err(|_| Error::Budget("row count exceeds address space".into()))?;
        let mut changes = Vec::new();
        changes
            .try_reserve_exact(total)
            .map_err(|_| Error::Budget("cold history row allocation failed".into()))?;
        let mut previous = expected.requested_after;
        let mut observed = 0usize;
        for group in &footer.groups {
            let group_rows = group.rows as usize;
            let mut columns: Vec<Vec<RuntimeValue>> = Vec::with_capacity(COLUMNS.len());
            for (page, (_, kind)) in group.pages.iter().zip(COLUMNS) {
                deadline(limits.deadline)?;
                let stored = &bytes[page.offset as usize..(page.offset + page.length) as usize];
                if sha256_hex(stored) != page.sha256 {
                    return Err(invalid("a page digest does not match").into());
                }
                let raw_length = page.raw_length as usize;
                let decompressed;
                let raw = if page.lz4 {
                    decompressed = lz4_flex::block::decompress(stored, raw_length)
                        .ok()
                        .filter(|raw| raw.len() == raw_length)
                        .ok_or_else(|| invalid("a page does not decompress to its size"))?;
                    &decompressed[..]
                } else {
                    stored
                };
                observed += raw.len();
                columns.push(match kind {
                    Kind::Text => read_text(raw, group_rows)?
                        .into_iter()
                        .map(|value| value.map_or(RuntimeValue::Null, RuntimeValue::String))
                        .collect(),
                    Kind::Unsigned => read_unsigned(raw, group_rows)?
                        .into_iter()
                        .map(|value| value.map_or(RuntimeValue::Null, RuntimeValue::Unsigned))
                        .collect(),
                });
            }
            let mut columns: Vec<_> = columns.into_iter().map(Vec::into_iter).collect();
            for index in 0..group_rows {
                deadline(limits.deadline)?;
                let mut values = BTreeMap::new();
                for (column, (name, _)) in columns.iter_mut().zip(COLUMNS) {
                    let value = column.next().expect("a column holds its group's rows");
                    values.insert(name.to_owned(), value);
                }
                let Some(RuntimeValue::Unsigned(cursor)) = values.get("cursor") else {
                    return Err(invalid("a row has no cursor").into());
                };
                let cursor = *cursor;
                if (index == 0 && cursor != group.first_cursor)
                    || (index + 1 == group_rows && cursor != group.last_cursor)
                {
                    return Err(invalid("a row group's cursors differ from its footer").into());
                }
                let row = QueryRow {
                    identity: format!("change:{cursor}"),
                    values,
                };
                changes.push(checked_change(row, expected, &mut previous)?);
            }
        }
        deadline(limits.deadline)?;
        Ok(DecodedColdHistoryPage {
            changes,
            encoded_bytes: bytes.len(),
            row_groups: footer.groups.len(),
            declared_uncompressed_bytes: footer.raw_bytes,
            observed_arrow_bytes: observed,
        })
    }
}

#[cfg(test)]
mod tests;

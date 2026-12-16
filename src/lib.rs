//! vCard 3.0 and 4.0 parsing and generation, shaped like the
//! [`vcard`](https://github.com/dryruby/vcard) Ruby gem.
//!
//! ```
//! use vcard::{TypedValue, VCard, VCardVersion};
//!
//! let mut card = VCard::new("Ada Lovelace");
//! card.emails.push(TypedValue {
//!     value: "ada@example.com".to_string(),
//!     types: vec!["WORK".to_string()],
//! });
//! let text = card.to_vcard();
//! assert!(text.contains("EMAIL;TYPE=WORK:ada@example.com\r\n"));
//! let parsed = VCard::parse(&text).unwrap();
//! assert_eq!(parsed.formatted_name, "Ada Lovelace");
//! assert_eq!(parsed.version, VCardVersion::V4_0);
//! ```
//!
//! # Supported
//!
//! - Reading and writing `VERSION` 3.0 and 4.0, `FN`, structured `N`, `ORG`,
//!   `TITLE`, multiple `TEL`/`EMAIL` properties with types, structured `ADR`,
//!   multiple `URL`s, `BDAY`, `NOTE`, `UID`, `REV`, and unknown properties kept
//!   in [`VCard::custom`].
//! - Line unfolding (CRLF or LF, leading space or tab), 75-octet folding that
//!   never splits a UTF-8 character, and TEXT escaping/unescaping.
//! - vCard 3.0 bare type parameters (`TEL;CELL:`), `TYPE=WORK,VOICE`,
//!   repeated `TYPE` parameters, and property group prefixes (`item1.EMAIL:`).
//!
//! # Limits
//!
//! - One card per input; content after `END:VCARD` is an error.
//! - `ORG` is stored as one text value; structural semicolons are escaped on
//!   output rather than preserved as a component list.
//! - `BDAY`, `URL`, `UID` and `REV` are kept as raw trimmed text.
//! - Quoted-printable `ENCODING=QUOTED-PRINTABLE` values (rare vCard 2.1/3.0
//!   producers) are not decoded.
//! - Single-valued properties use the first occurrence; extra `FN` or `N`
//!   lines are ignored.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::fmt;
use std::str::FromStr;

use thiserror::Error;

/// vCard format version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VCardVersion {
    /// vCard 3.0 (RFC 2426).
    V3_0,
    /// vCard 4.0 (RFC 6350).
    V4_0,
}

impl VCardVersion {
    fn as_str(self) -> &'static str {
        match self {
            VCardVersion::V3_0 => "3.0",
            VCardVersion::V4_0 => "4.0",
        }
    }
}

/// A value with optional uppercase type parameters (for `TEL`/`EMAIL`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TypedValue {
    /// Unescaped value text.
    pub value: String,
    /// Uppercase types such as `WORK`, `HOME`, `CELL`.
    pub types: Vec<String>,
}

/// Structured `N` name components.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Name {
    /// Family name.
    pub family: String,
    /// Given name.
    pub given: String,
    /// Additional names (comma-separated in the wire format).
    pub additional: Vec<String>,
    /// Honorific prefixes (comma-separated in the wire format).
    pub prefixes: Vec<String>,
    /// Honorific suffixes (comma-separated in the wire format).
    pub suffixes: Vec<String>,
}

/// Structured `ADR` address components (the seven vCard components).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Address {
    /// Post office box.
    pub pobox: String,
    /// Extended address.
    pub extended: String,
    /// Street address.
    pub street: String,
    /// Locality (city).
    pub locality: String,
    /// Region (state/province).
    pub region: String,
    /// Postal code.
    pub postal_code: String,
    /// Country name.
    pub country: String,
    /// Uppercase types such as `HOME`, `WORK`.
    pub types: Vec<String>,
}

/// An unknown property preserved with its name, params and raw value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    /// Uppercase property name.
    pub name: String,
    /// Parameters as `(KEY, value)` pairs with uppercase keys and unquoted values.
    pub params: Vec<(String, String)>,
    /// Raw value (escape sequences preserved).
    pub value: String,
}

/// A parsed vCard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VCard {
    /// Version from the `VERSION` property.
    pub version: VCardVersion,
    /// Formatted name from `FN` (required).
    pub formatted_name: String,
    /// Structured name from `N`.
    pub name: Option<Name>,
    /// Organization from `ORG` (text value).
    pub org: Option<String>,
    /// Job title from `TITLE`.
    pub title: Option<String>,
    /// Email addresses in document order.
    pub emails: Vec<TypedValue>,
    /// Telephone numbers in document order.
    pub phones: Vec<TypedValue>,
    /// Postal addresses in document order.
    pub addresses: Vec<Address>,
    /// URLs in document order (raw trimmed text).
    pub urls: Vec<String>,
    /// Birthday as raw trimmed text.
    pub birthday: Option<String>,
    /// Note text from `NOTE` (unescaped).
    pub note: Option<String>,
    /// UID as raw trimmed text.
    pub uid: Option<String>,
    /// Revision as raw trimmed text.
    pub rev: Option<String>,
    /// Unknown properties preserved in order with raw values.
    pub custom: Vec<Property>,
}

impl VCard {
    /// Create a vCard 4.0 with only `FN` set.
    pub fn new(formatted_name: impl Into<String>) -> VCard {
        VCard {
            version: VCardVersion::V4_0,
            formatted_name: formatted_name.into(),
            name: None,
            org: None,
            title: None,
            emails: Vec::new(),
            phones: Vec::new(),
            addresses: Vec::new(),
            urls: Vec::new(),
            birthday: None,
            note: None,
            uid: None,
            rev: None,
            custom: Vec::new(),
        }
    }

    /// Parse a single vCard. See the crate docs for supported features.
    pub fn parse(input: &str) -> Result<VCard, VCardError> {
        let logical = unfold(input)?;
        let first = logical.first().ok_or(VCardError::MissingBegin)?;
        if !is_component(first, "BEGIN", "VCARD") {
            return Err(VCardError::MissingBegin);
        }
        let last = logical.last().ok_or(VCardError::MissingEnd)?;
        if !is_component(last, "END", "VCARD") {
            return Err(VCardError::MissingEnd);
        }

        let mut version: Option<VCardVersion> = None;
        let mut version_raw: Option<String> = None;
        let mut version_seen = false;
        let mut formatted_name: Option<String> = None;
        let mut name: Option<Name> = None;
        let mut org: Option<String> = None;
        let mut title: Option<String> = None;
        let mut emails: Vec<TypedValue> = Vec::new();
        let mut phones: Vec<TypedValue> = Vec::new();
        let mut addresses: Vec<Address> = Vec::new();
        let mut urls: Vec<String> = Vec::new();
        let mut birthday: Option<String> = None;
        let mut note: Option<String> = None;
        let mut uid: Option<String> = None;
        let mut rev: Option<String> = None;
        let mut custom: Vec<Property> = Vec::new();

        if logical.len() < 2 {
            return Err(VCardError::MissingEnd);
        }
        for line in &logical[1..logical.len() - 1] {
            let parsed = parse_content_line(line)?;
            match parsed.name.as_str() {
                "BEGIN" | "END" => {
                    return Err(VCardError::MalformedLine(format!(
                        "nested component not supported: {line}"
                    )));
                }
                "VERSION" => {
                    if !version_seen {
                        version_seen = true;
                        let value = parsed.value.trim();
                        match value {
                            "3.0" => version = Some(VCardVersion::V3_0),
                            "4.0" => version = Some(VCardVersion::V4_0),
                            other => version_raw = Some(other.to_string()),
                        }
                    }
                }
                "FN" => {
                    if formatted_name.is_none() {
                        formatted_name = Some(unescape_text(&parsed.value));
                    }
                }
                "N" => {
                    if name.is_none() {
                        name = Some(parse_name(&parsed.value));
                    }
                }
                "ORG" => {
                    if org.is_none() {
                        org = Some(unescape_text(&parsed.value));
                    }
                }
                "TITLE" => {
                    if title.is_none() {
                        title = Some(unescape_text(&parsed.value));
                    }
                }
                "TEL" => phones.push(TypedValue {
                    value: unescape_text(&parsed.value),
                    types: parsed.types,
                }),
                "EMAIL" => emails.push(TypedValue {
                    value: unescape_text(&parsed.value),
                    types: parsed.types,
                }),
                "ADR" => addresses.push(parse_address(&parsed.value, parsed.types)),
                "URL" => {
                    let value = parsed.value.trim();
                    if !value.is_empty() {
                        urls.push(value.to_string());
                    }
                }
                "BDAY" => {
                    if birthday.is_none() && !parsed.value.trim().is_empty() {
                        birthday = Some(parsed.value.trim().to_string());
                    }
                }
                "NOTE" => {
                    if note.is_none() {
                        note = Some(unescape_text(&parsed.value));
                    }
                }
                "UID" => {
                    if uid.is_none() && !parsed.value.trim().is_empty() {
                        uid = Some(parsed.value.trim().to_string());
                    }
                }
                "REV" => {
                    if rev.is_none() && !parsed.value.trim().is_empty() {
                        rev = Some(parsed.value.trim().to_string());
                    }
                }
                _ => custom.push(Property {
                    name: parsed.name,
                    params: parsed.params,
                    value: parsed.value,
                }),
            }
        }

        let version = if let Some(version) = version {
            version
        } else if let Some(raw) = version_raw {
            return Err(VCardError::UnsupportedVersion(raw));
        } else {
            return Err(VCardError::MissingVersion);
        };
        let formatted_name = formatted_name.ok_or(VCardError::MissingFormattedName)?;

        Ok(VCard {
            version,
            formatted_name,
            name,
            org,
            title,
            emails,
            phones,
            addresses,
            urls,
            birthday,
            note,
            uid,
            rev,
            custom,
        })
    }

    /// Serialize to vCard text with CRLF line endings and 75-octet folding.
    pub fn to_vcard(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        lines.push("BEGIN:VCARD".to_string());
        lines.push(format!("VERSION:{}", self.version.as_str()));
        lines.push(format!("FN:{}", escape_text(&self.formatted_name)));
        if let Some(name) = &self.name {
            let additional = join_escaped(&name.additional);
            let prefixes = join_escaped(&name.prefixes);
            let suffixes = join_escaped(&name.suffixes);
            lines.push(format!(
                "N:{};{};{};{};{}",
                escape_text(&name.family),
                escape_text(&name.given),
                additional,
                prefixes,
                suffixes
            ));
        }
        if let Some(org) = &self.org {
            lines.push(format!("ORG:{}", escape_text(org)));
        }
        if let Some(title) = &self.title {
            lines.push(format!("TITLE:{}", escape_text(title)));
        }
        for phone in &self.phones {
            lines.push(typed_line("TEL", phone));
        }
        for email in &self.emails {
            lines.push(typed_line("EMAIL", email));
        }
        for address in &self.addresses {
            let components = [
                &address.pobox,
                &address.extended,
                &address.street,
                &address.locality,
                &address.region,
                &address.postal_code,
                &address.country,
            ]
            .map(|part| escape_text(part))
            .join(";");
            let mut line = String::from("ADR");
            push_types(&mut line, &address.types);
            line.push(':');
            line.push_str(&components);
            lines.push(line);
        }
        for url in &self.urls {
            lines.push(format!("URL:{}", sanitize_single_line(url.trim())));
        }
        if let Some(birthday) = &self.birthday {
            lines.push(format!("BDAY:{}", sanitize_single_line(birthday.trim())));
        }
        if let Some(note) = &self.note {
            lines.push(format!("NOTE:{}", escape_text(note)));
        }
        if let Some(uid) = &self.uid {
            lines.push(format!("UID:{}", sanitize_single_line(uid.trim())));
        }
        if let Some(rev) = &self.rev {
            lines.push(format!("REV:{}", sanitize_single_line(rev.trim())));
        }
        for prop in &self.custom {
            lines.push(format_custom_property(prop));
        }
        lines.push("END:VCARD".to_string());

        let mut out = String::new();
        for line in lines {
            out.push_str(&fold_line(&line));
            out.push_str("\r\n");
        }
        out
    }
}

impl fmt::Display for VCard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_vcard())
    }
}

impl FromStr for VCard {
    type Err = VCardError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        VCard::parse(s)
    }
}

/// Errors from parsing vCard text.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VCardError {
    /// The input did not start with `BEGIN:VCARD`.
    #[error("missing BEGIN:VCARD")]
    MissingBegin,
    /// The card did not end with `END:VCARD`.
    #[error("missing END:VCARD")]
    MissingEnd,
    /// No `VERSION` property was present.
    #[error("missing VERSION")]
    MissingVersion,
    /// The `VERSION` value was neither `3.0` nor `4.0`.
    #[error("unsupported vCard version: {0}")]
    UnsupportedVersion(String),
    /// No `FN` property was present.
    #[error("missing FN (formatted name)")]
    MissingFormattedName,
    /// A content line was malformed or a nested component appeared.
    #[error("malformed line: {0}")]
    MalformedLine(String),
}

// ---------------------------------------------------------------------------
// Parsing helpers
// ---------------------------------------------------------------------------

struct ContentLine {
    name: String,
    params: Vec<(String, String)>,
    types: Vec<String>,
    value: String,
}

fn is_component(line: &str, keyword: &str, name: &str) -> bool {
    match line.split_once(':') {
        Some((left, value)) => {
            left.trim().eq_ignore_ascii_case(keyword) && value.trim().eq_ignore_ascii_case(name)
        }
        None => false,
    }
}

fn unfold(input: &str) -> Result<Vec<String>, VCardError> {
    let mut logical: Vec<String> = Vec::new();
    for raw in input.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            match logical.last_mut() {
                Some(previous) => previous.push_str(&line[1..]),
                None => {
                    return Err(VCardError::MalformedLine(
                        "continuation line without a previous line".to_string(),
                    ))
                }
            }
        } else {
            logical.push(line.to_string());
        }
    }
    Ok(logical)
}

fn find_unquoted(input: &str, needle: char) -> Option<usize> {
    let mut quoted = false;
    let mut escaped = false;
    for (index, ch) in input.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if quoted && ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            quoted = !quoted;
            continue;
        }
        if !quoted && ch == needle {
            return Some(index);
        }
    }
    None
}

fn split_unquoted(input: &str, sep: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for ch in input.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if quoted && ch == '\\' {
            current.push(ch);
            escaped = true;
            continue;
        }
        if ch == '"' {
            quoted = !quoted;
            current.push(ch);
            continue;
        }
        if !quoted && ch == sep {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }
    parts.push(current);
    parts
}

fn unquote_param(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        let inner = &trimmed[1..trimmed.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next() {
                    Some(next) => out.push(next),
                    None => out.push('\\'),
                }
            } else {
                out.push(ch);
            }
        }
        out
    } else {
        trimmed.to_string()
    }
}

fn parse_content_line(line: &str) -> Result<ContentLine, VCardError> {
    let colon =
        find_unquoted(line, ':').ok_or_else(|| VCardError::MalformedLine(line.to_string()))?;
    let (left, value) = (&line[..colon], &line[colon + 1..]);
    let segments = split_unquoted(left, ';');

    let raw_name = segments[0].trim();
    let name_part = raw_name.rsplit('.').next().unwrap_or(raw_name).trim();
    let name = name_part.to_ascii_uppercase();
    if name.is_empty() {
        return Err(VCardError::MalformedLine(line.to_string()));
    }

    let mut params: Vec<(String, String)> = Vec::new();
    let mut types: Vec<String> = Vec::new();
    for segment in &segments[1..] {
        let segment = segment.trim();
        if segment.is_empty() {
            continue;
        }
        match segment.find('=') {
            Some(equals) => {
                let key = segment[..equals].trim().to_ascii_uppercase();
                if key.is_empty() {
                    return Err(VCardError::MalformedLine(line.to_string()));
                }
                let param_value = unquote_param(&segment[equals + 1..]);
                if key == "TYPE" {
                    for item in param_value.split(',') {
                        let item = item.trim().to_ascii_uppercase();
                        if !item.is_empty() {
                            types.push(item);
                        }
                    }
                }
                params.push((key, param_value));
            }
            None => {
                // vCard 3.0 bare type parameter, e.g. TEL;CELL:...
                let bare = unquote_param(segment).trim().to_ascii_uppercase();
                if !bare.is_empty() {
                    types.push(bare.clone());
                    params.push(("TYPE".to_string(), bare));
                }
            }
        }
    }

    Ok(ContentLine {
        name,
        params,
        types,
        value: value.to_string(),
    })
}

fn unescape_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(',') => out.push(','),
                Some(';') => out.push(';'),
                Some('\\') => out.push('\\'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn escape_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push_str("\\n");
            }
            '\n' => out.push_str("\\n"),
            _ => out.push(ch),
        }
    }
    out
}

fn split_unescaped(input: &str, sep: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for ch in input.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            current.push(ch);
            escaped = true;
            continue;
        }
        if ch == sep {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }
    parts.push(current);
    parts
}

fn parse_name(raw: &str) -> Name {
    let pieces = split_unescaped(raw, ';');
    let component = |index: usize| -> &str {
        pieces
            .get(index)
            .map(std::string::String::as_str)
            .unwrap_or("")
    };
    Name {
        family: unescape_text(component(0)),
        given: unescape_text(component(1)),
        additional: split_unescaped(component(2), ',')
            .into_iter()
            .filter(|item| !item.is_empty())
            .map(|item| unescape_text(&item))
            .collect(),
        prefixes: split_unescaped(component(3), ',')
            .into_iter()
            .filter(|item| !item.is_empty())
            .map(|item| unescape_text(&item))
            .collect(),
        suffixes: split_unescaped(component(4), ',')
            .into_iter()
            .filter(|item| !item.is_empty())
            .map(|item| unescape_text(&item))
            .collect(),
    }
}

fn parse_address(raw: &str, types: Vec<String>) -> Address {
    let pieces = split_unescaped(raw, ';');
    let component = |index: usize| -> String {
        pieces
            .get(index)
            .map(|piece| unescape_text(piece))
            .unwrap_or_default()
    };
    Address {
        pobox: component(0),
        extended: component(1),
        street: component(2),
        locality: component(3),
        region: component(4),
        postal_code: component(5),
        country: component(6),
        types,
    }
}

// ---------------------------------------------------------------------------
// Serialization helpers
// ---------------------------------------------------------------------------

fn join_escaped(items: &[String]) -> String {
    items
        .iter()
        .map(|item| escape_text(item))
        .collect::<Vec<_>>()
        .join(",")
}

fn sanitize_single_line(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(' ');
            }
            '\n' => out.push(' '),
            control if control.is_control() => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

fn quote_param(value: &str) -> String {
    let clean = sanitize_single_line(value);
    let needs_quotes = clean.is_empty()
        || clean
            .chars()
            .any(|ch| matches!(ch, ':' | ';' | ',' | '"' | ' ' | '\t'));
    if !needs_quotes {
        return clean;
    }
    let mut out = String::with_capacity(clean.len() + 2);
    out.push('"');
    for ch in clean.chars() {
        if ch == '"' || ch == '\\' {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

fn push_types(line: &mut String, types: &[String]) {
    let cleaned: Vec<String> = types
        .iter()
        .map(|item| sanitize_single_line(item.trim()).to_ascii_uppercase())
        .filter(|item| !item.is_empty())
        .collect();
    if cleaned.is_empty() {
        return;
    }
    line.push_str(";TYPE=");
    line.push_str(&cleaned.join(","));
}

fn typed_line(name: &str, value: &TypedValue) -> String {
    let mut line = String::from(name);
    push_types(&mut line, &value.types);
    line.push(':');
    line.push_str(&escape_text(&value.value));
    line
}

fn format_custom_property(prop: &Property) -> String {
    let mut line = sanitize_single_line(&prop.name);
    for (key, value) in &prop.params {
        line.push(';');
        line.push_str(&sanitize_single_line(key));
        line.push('=');
        line.push_str(&quote_param(value));
    }
    line.push(':');
    line.push_str(&sanitize_single_line(&prop.value));
    line
}

fn fold_line(line: &str) -> String {
    const LIMIT: usize = 75;
    let mut out = String::with_capacity(line.len() + 8);
    let mut used = 0usize;
    for ch in line.chars() {
        let width = ch.len_utf8();
        if used + width > LIMIT {
            out.push_str("\r\n ");
            used = 1;
        }
        out.push(ch);
        used += width;
    }
    out
}

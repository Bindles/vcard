# vcard

[![CI](https://github.com/Bindles/vcard/actions/workflows/ci.yml/badge.svg)](https://github.com/Bindles/vcard/actions/workflows/ci.yml)

vCard 3.0 and 4.0 parsing and generation for Rust, shaped like the Ruby
[`vcard`](https://github.com/dryruby/vcard) gem.

**Ports:** `vcard` gem.

Part of [#rustports](https://github.com/Bindles/bindles#rust-ports-rustports).

Online: [GitHub][port-repo] · [Docs][port-docs] ·
[How and why][port-blog] · [Map][port-map].

[port-repo]: https://github.com/Bindles/vcard
[port-docs]: https://bindles-rust-ports-7k5h3q.freebuff.site/docs/vcard
[port-blog]: https://bindles-rust-ports-7k5h3q.freebuff.site/blog/vcard-how-and-why
[port-map]: https://github.com/Bindles/bindles#rust-ports-rustports

## Install

Not on crates.io yet. Use a git dependency:

```toml
[dependencies]
vcard = { git = "https://github.com/Bindles/vcard" }
```

Default dependencies: `thiserror`.

## Quick start

```rust
use vcard::{Address, TypedValue, VCard};

let mut card = VCard::new("Ada Lovelace");
card.emails.push(TypedValue {
    value: "ada@example.com".into(),
    types: vec!["WORK".into()],
});
card.addresses.push(Address {
    street: "10 Downing St".into(),
    locality: "London".into(),
    country: "United Kingdom".into(),
    types: vec!["HOME".into()],
    ..Address::default()
});

let text = card.to_vcard(); // CRLF, folded at 75 octets
let parsed = VCard::parse(&text).unwrap();
assert_eq!(parsed.formatted_name, "Ada Lovelace");
assert_eq!(parsed.emails[0].value, "ada@example.com");
```

## API

| Item | Purpose |
|---|---|
| `VCard` | `new(formatted_name)`, `parse`, `to_vcard`; public fields: `version`, `formatted_name`, `name`, `org`, `title`, `emails`, `phones`, `addresses`, `urls`, `birthday`, `note`, `uid`, `rev`, `custom`. Implements `Display` and `FromStr`. |
| `VCardVersion` | `V3_0`, `V4_0`. |
| `Name` | Structured `N`: `family`, `given`, `additional`, `prefixes`, `suffixes`. |
| `Address` | Structured `ADR`: `pobox`, `extended`, `street`, `locality`, `region`, `postal_code`, `country`, `types`. |
| `TypedValue` | `value` plus uppercase `types` for `TEL` and `EMAIL`. |
| `Property` | Unknown property preserved with uppercase `name`, `params` and raw `value`. |
| `VCardError` | `MissingBegin`, `MissingEnd`, `MissingVersion`, `UnsupportedVersion`, `MissingFormattedName`, `MalformedLine`. |

## Behaviour notes and divergences

- Parsing accepts CRLF or LF, folded lines (leading space or tab), vCard 3.0
  bare type parameters (`TEL;CELL:`), `TYPE=WORK,VOICE`, repeated `TYPE`
  parameters, and a leading property group (`item1.EMAIL:` becomes `EMAIL`).
- Types are normalized to uppercase. `TYPE` params are rendered as
  `;TYPE=WORK,VOICE` on output.
- Structured `N` has five components (`family;given;additional;prefixes;suffixes`);
  `additional`, `prefixes` and `suffixes` are comma-separated lists. Structured
  `ADR` has seven components. Missing components become empty strings and
  escape sequences (`\\`, `\;`, `\,`, `\n`) are decoded in TEXT values.
- Output order: `BEGIN:VCARD`, `VERSION`, `FN`, `N`, `ORG`, `TITLE`, `TEL`(s),
  `EMAIL`(s), `ADR`(s), `URL`(s), `BDAY`, `NOTE`, `UID`, `REV`, custom
  properties, `END:VCARD`.
- Folding is at 75 octets per physical line (continuation lines start with a
  space and stay at most 75 octets) and never splits a UTF-8 character. Output
  always uses CRLF.
- `ORG` is stored as one text value; if it contains structural semicolons they
  are escaped on output, so `ORG:Acme;Engineering` round-trips as
  `ORG:Acme\;Engineering` with the same `org` value.
- `BDAY`, `URL`, `UID` and `REV` are kept as raw trimmed text; `NOTE`, `TITLE`
  and `FN` are TEXT values and are escaped/unescaped.

## Limits

- One card per input: a second `BEGIN:VCARD` (or trailing content) is an error.
- Quoted-printable (`ENCODING=QUOTED-PRINTABLE`) values are not decoded.
- Single-valued properties keep the first occurrence; extra `FN`/`N`/`ORG`/
  `TITLE`/`BDAY`/`NOTE`/`UID`/`REV` lines are ignored.
- Line breaks and other control characters in user-supplied raw custom property
  values, names and parameter values are replaced with spaces on output to
  prevent line injection; CRLF counts as one space.
- All `TYPE` parameters on a known property are merged in encounter order
  (repeated `TYPE=...`, bare vCard 3.0 types and comma-separated lists all add
  entries). Other parameters on known properties are ignored; custom properties
  keep every parameter.

## Tests

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

The suite covers vCard 3.0 and 4.0 parsing, folded lines and 75-octet folding,
structured names and addresses, escaping, repeated parameters, control-character
sanitization, round trips, malformed input and every error variant.

## License

MIT. See [LICENSE](LICENSE).

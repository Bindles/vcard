use vcard::{Address, Name, Property, TypedValue, VCard, VCardError, VCardVersion};

fn assert_crlf_only(text: &str) {
    assert!(!text.is_empty());
    assert!(!text.replace("\r\n", "").contains('\n'), "found a bare LF");
    assert!(!text.replace("\r\n", "").contains('\r'), "found a bare CR");
    assert!(text.ends_with("\r\n"), "output must end with CRLF");
}

fn full_v4_text() -> String {
    [
        "BEGIN:VCARD",
        "VERSION:4.0",
        "FN:Ada Lovelace",
        "N:Lovelace;Ada;Augusta,King;Countess;Jr.,PhD",
        "ORG:Analytical Engine Lab",
        "TITLE:Mathematician",
        "TEL;TYPE=WORK,VOICE:+44 20 7946 0000",
        "TEL;TYPE=CELL:+44 7700 900123",
        "EMAIL;TYPE=WORK:ada@example.com",
        "EMAIL;TYPE=HOME,INTERNET:ada@home.example",
        "ADR;TYPE=HOME:PO 1;Suite 2;10 Downing St;London;Greater London;SW1A 2AA;United Kingdom",
        "URL:https://example.com/ada",
        "URL:https://analytical.example.org",
        "BDAY:18151210",
        "NOTE:First programmer\\, wrote notes\\; and loved math\\nSecond line",
        "UID:urn:uuid:ada-1",
        "REV:20261215T090000Z",
        "X-CUSTOM;X-FLAG=on:raw\\,value",
        "END:VCARD",
    ]
    .into_iter()
    .map(|line| format!("{line}\r\n"))
    .collect()
}

#[test]
fn parses_a_full_vcard_4() {
    let card = VCard::parse(&full_v4_text()).expect("vcard parses");
    assert_eq!(card.version, VCardVersion::V4_0);
    assert_eq!(card.formatted_name, "Ada Lovelace");
    assert_eq!(
        card.name,
        Some(Name {
            family: "Lovelace".to_string(),
            given: "Ada".to_string(),
            additional: vec!["Augusta".to_string(), "King".to_string()],
            prefixes: vec!["Countess".to_string()],
            suffixes: vec!["Jr.".to_string(), "PhD".to_string()],
        })
    );
    assert_eq!(card.org.as_deref(), Some("Analytical Engine Lab"));
    assert_eq!(card.title.as_deref(), Some("Mathematician"));
    assert_eq!(
        card.phones,
        vec![
            TypedValue {
                value: "+44 20 7946 0000".to_string(),
                types: vec!["WORK".to_string(), "VOICE".to_string()],
            },
            TypedValue {
                value: "+44 7700 900123".to_string(),
                types: vec!["CELL".to_string()],
            },
        ]
    );
    assert_eq!(
        card.emails,
        vec![
            TypedValue {
                value: "ada@example.com".to_string(),
                types: vec!["WORK".to_string()],
            },
            TypedValue {
                value: "ada@home.example".to_string(),
                types: vec!["HOME".to_string(), "INTERNET".to_string()],
            },
        ]
    );
    assert_eq!(
        card.addresses,
        vec![Address {
            pobox: "PO 1".to_string(),
            extended: "Suite 2".to_string(),
            street: "10 Downing St".to_string(),
            locality: "London".to_string(),
            region: "Greater London".to_string(),
            postal_code: "SW1A 2AA".to_string(),
            country: "United Kingdom".to_string(),
            types: vec!["HOME".to_string()],
        }]
    );
    assert_eq!(
        card.urls,
        vec![
            "https://example.com/ada".to_string(),
            "https://analytical.example.org".to_string(),
        ]
    );
    assert_eq!(card.birthday.as_deref(), Some("18151210"));
    assert_eq!(
        card.note.as_deref(),
        Some("First programmer, wrote notes; and loved math\nSecond line")
    );
    assert_eq!(card.uid.as_deref(), Some("urn:uuid:ada-1"));
    assert_eq!(card.rev.as_deref(), Some("20261215T090000Z"));
    assert_eq!(
        card.custom,
        vec![Property {
            name: "X-CUSTOM".to_string(),
            params: vec![("X-FLAG".to_string(), "on".to_string())],
            value: "raw\\,value".to_string(),
        }]
    );
}

#[test]
fn full_v4_card_round_trips() {
    let card = VCard::parse(&full_v4_text()).expect("vcard parses");
    let text = card.to_vcard();
    assert_crlf_only(&text);
    assert!(text.starts_with("BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Ada Lovelace\r\n"));
    assert!(text.contains("N:Lovelace;Ada;Augusta,King;Countess;Jr.,PhD\r\n"));
    assert!(text.contains("TEL;TYPE=WORK,VOICE:+44 20 7946 0000\r\n"));
    assert!(text.contains("EMAIL;TYPE=HOME,INTERNET:ada@home.example\r\n"));
    // This ADR line is longer than 75 octets, so it is folded; unfolding
    // restores the full line.
    let unfolded = text.replace("\r\n ", "");
    assert!(unfolded.contains(
        "ADR;TYPE=HOME:PO 1;Suite 2;10 Downing St;London;Greater London;SW1A 2AA;United Kingdom\r\n"
    ));
    assert!(
        text.contains("NOTE:First programmer\\, wrote notes\\; and loved math\\nSecond line\r\n")
    );
    assert!(text.contains("X-CUSTOM;X-FLAG=on:raw\\,value\r\n"));
    assert!(text.ends_with("END:VCARD\r\n"));

    let again = VCard::parse(&text).expect("round trip parses");
    assert_eq!(again, card);
}

#[test]
fn parses_vcard_3_with_bare_types_groups_and_lf() {
    let text = concat!(
        "BEGIN:VCARD\n",
        "VERSION:3.0\n",
        "FN:John Doe\n",
        "N:Doe;John;;;\n",
        "TEL;CELL:+1-555-0100\n",
        "TEL;WORK;VOICE:+1-555-0101\n",
        "EMAIL;TYPE=INTERNET,WORK:john@example.com\n",
        "ADR;WORK:;;42 Main St;Springfield;IL;62704;USA\n",
        "item1.EMAIL:john.second@example.com\n",
        "END:VCARD\n"
    );
    let card = VCard::parse(text).expect("vcard parses");
    assert_eq!(card.version, VCardVersion::V3_0);
    assert_eq!(card.formatted_name, "John Doe");
    assert_eq!(
        card.name,
        Some(Name {
            family: "Doe".to_string(),
            given: "John".to_string(),
            ..Name::default()
        })
    );
    assert_eq!(
        card.phones,
        vec![
            TypedValue {
                value: "+1-555-0100".to_string(),
                types: vec!["CELL".to_string()],
            },
            TypedValue {
                value: "+1-555-0101".to_string(),
                types: vec!["WORK".to_string(), "VOICE".to_string()],
            },
        ]
    );
    assert_eq!(
        card.emails,
        vec![
            TypedValue {
                value: "john@example.com".to_string(),
                types: vec!["INTERNET".to_string(), "WORK".to_string()],
            },
            TypedValue {
                value: "john.second@example.com".to_string(),
                types: vec![],
            },
        ]
    );
    assert_eq!(
        card.addresses,
        vec![Address {
            street: "42 Main St".to_string(),
            locality: "Springfield".to_string(),
            region: "IL".to_string(),
            postal_code: "62704".to_string(),
            country: "USA".to_string(),
            types: vec!["WORK".to_string()],
            ..Address::default()
        }]
    );

    // Group-prefixed EMAIL is normalized to a plain EMAIL line with TYPE params.
    let out = card.to_vcard();
    assert_crlf_only(&out);
    assert!(out.contains("VERSION:3.0\r\n"));
    assert!(out.contains("TEL;TYPE=CELL:+1-555-0100\r\n"));
    assert!(out.contains("TEL;TYPE=WORK,VOICE:+1-555-0101\r\n"));
    assert!(out.contains("EMAIL;TYPE=INTERNET,WORK:john@example.com\r\n"));
    assert!(out.contains("EMAIL:john.second@example.com\r\n"));
    assert!(out.contains("ADR;TYPE=WORK:;;42 Main St;Springfield;IL;62704;USA\r\n"));
    assert_eq!(VCard::parse(&out).expect("round trip parses"), card);
}

#[test]
fn unfolded_lines_and_escaped_structured_values() {
    let text = concat!(
        "BEGIN:VCARD\r\n",
        "VERSION:4.0\r\n",
        "FN:Folding\r\n",
        "  Test Name\r\n",
        "N:Doe\\;Sr.;Jane\\, Ann;Mid;Dr.;\r\n",
        "ADR;TYPE=WORK:;;Line 1\\, Apt 2\\; Floor 3;City;State;12345;Country\r\n",
        "NOTE:Line one\\nLine two\r\n",
        "END:VCARD\r\n"
    );
    let card = VCard::parse(text).expect("vcard parses");
    assert_eq!(card.formatted_name, "Folding Test Name");
    assert_eq!(
        card.name,
        Some(Name {
            family: "Doe;Sr.".to_string(),
            given: "Jane, Ann".to_string(),
            additional: vec!["Mid".to_string()],
            prefixes: vec!["Dr.".to_string()],
            suffixes: vec![],
        })
    );
    assert_eq!(card.addresses[0].street, "Line 1, Apt 2; Floor 3");
    assert_eq!(card.addresses[0].locality, "City");
    assert_eq!(card.addresses[0].country, "Country");
    assert_eq!(card.note.as_deref(), Some("Line one\nLine two"));

    let out = card.to_vcard();
    assert!(out.contains("FN:Folding Test Name\r\n"));
    assert!(out.contains("N:Doe\\;Sr.;Jane\\, Ann;Mid;Dr.;\r\n"));
    assert!(out.contains("ADR;TYPE=WORK:;;Line 1\\, Apt 2\\; Floor 3;City;State;12345;Country\r\n"));
    let again = VCard::parse(&out).expect("round trip parses");
    assert_eq!(again, card);
}

#[test]
fn tab_continuation_and_missing_structured_components() {
    let text = concat!(
        "BEGIN:VCARD\n",
        "VERSION:4.0\n",
        "FN:Tab Folded\n",
        "\tName\n",
        "N:Doe;John\n",
        "ADR:;;Street Only\n",
        "ORG:Acme;Engineering\n",
        "END:VCARD\n"
    );
    let card = VCard::parse(text).expect("vcard parses");
    assert_eq!(card.formatted_name, "Tab FoldedName");
    let name = card.name.as_ref().expect("N parsed");
    assert_eq!(name.family, "Doe");
    assert_eq!(name.given, "John");
    assert!(name.additional.is_empty());
    assert!(name.prefixes.is_empty());
    assert!(name.suffixes.is_empty());

    let address = &card.addresses[0];
    assert_eq!(address.street, "Street Only");
    assert_eq!(address.pobox, "");
    assert_eq!(address.country, "");
    assert!(address.types.is_empty());

    // ORG is stored as one text value, so the structural semicolon is escaped.
    assert_eq!(card.org.as_deref(), Some("Acme;Engineering"));
    let out = card.to_vcard();
    assert!(out.contains("ORG:Acme\\;Engineering\r\n"));
    let again = VCard::parse(&out).expect("round trip parses");
    assert_eq!(again, card);
}

#[test]
fn new_card_defaults_and_minimal_output() {
    let card = VCard::new("Ada Lovelace");
    assert_eq!(card.version, VCardVersion::V4_0);
    assert!(card.name.is_none());
    assert!(card.emails.is_empty());
    assert!(card.phones.is_empty());
    assert!(card.addresses.is_empty());
    assert!(card.urls.is_empty());
    assert_eq!(card.org, None);
    assert_eq!(card.title, None);
    assert_eq!(card.birthday, None);
    assert_eq!(card.note, None);
    assert_eq!(card.uid, None);
    assert_eq!(card.rev, None);
    assert!(card.custom.is_empty());
    assert_eq!(
        card.to_vcard(),
        "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Ada Lovelace\r\nEND:VCARD\r\n"
    );
}

#[test]
fn programmatic_card_serializes_in_contract_order() {
    let mut card = VCard::new("Grace Hopper");
    card.version = VCardVersion::V3_0;
    card.name = Some(Name {
        family: "Hopper".to_string(),
        given: "Grace".to_string(),
        additional: vec!["Brewster".to_string()],
        prefixes: vec!["Rear Admiral".to_string()],
        suffixes: vec![],
    });
    card.org = Some("US Navy".to_string());
    card.title = Some("Computer Scientist".to_string());
    card.phones.push(TypedValue {
        value: "+1-555-0199".to_string(),
        types: vec!["WORK".to_string(), "VOICE".to_string()],
    });
    card.emails.push(TypedValue {
        value: "grace@example.com".to_string(),
        types: vec!["WORK".to_string()],
    });
    card.addresses.push(Address {
        street: "1 Compiler Way".to_string(),
        locality: "Arlington".to_string(),
        region: "VA".to_string(),
        postal_code: "22201".to_string(),
        country: "USA".to_string(),
        types: vec!["WORK".to_string()],
        ..Address::default()
    });
    card.urls.push("https://example.com/grace".to_string());
    card.birthday = Some("19061209".to_string());
    card.note = Some("COBOL; FLOW-MATIC, compilers".to_string());
    card.uid = Some("urn:uuid:grace-1".to_string());
    card.rev = Some("20261215T090000Z".to_string());
    card.custom.push(Property {
        name: "X-PROP".to_string(),
        params: vec![("X-NOTE".to_string(), "a, b; c: d".to_string())],
        value: "raw value".to_string(),
    });

    let text = card.to_vcard();
    assert_crlf_only(&text);
    let expected_lines = [
        "BEGIN:VCARD",
        "VERSION:3.0",
        "FN:Grace Hopper",
        "N:Hopper;Grace;Brewster;Rear Admiral;",
        "ORG:US Navy",
        "TITLE:Computer Scientist",
        "TEL;TYPE=WORK,VOICE:+1-555-0199",
        "EMAIL;TYPE=WORK:grace@example.com",
        "ADR;TYPE=WORK:;;1 Compiler Way;Arlington;VA;22201;USA",
        "URL:https://example.com/grace",
        "BDAY:19061209",
        "NOTE:COBOL\\; FLOW-MATIC\\, compilers",
        "UID:urn:uuid:grace-1",
        "REV:20261215T090000Z",
        "X-PROP;X-NOTE=\"a, b; c: d\":raw value",
        "END:VCARD",
    ];
    let body: Vec<&str> = text.split("\r\n").filter(|line| !line.is_empty()).collect();
    assert_eq!(body, expected_lines);

    let parsed = VCard::parse(&text).expect("round trip parses");
    assert_eq!(parsed, card);
    assert_eq!(format!("{card}"), text);
    let via_from_str: VCard = text.parse().expect("FromStr works");
    assert_eq!(via_from_str, card);
}

#[test]
fn folds_long_unicode_lines_at_75_octets() {
    let mut card = VCard::new("Fold Tester");
    let long_note = "予定".repeat(60) + &"é".repeat(40);
    card.note = Some(long_note.clone());
    card.formatted_name = "N".repeat(180);

    let text = card.to_vcard();
    assert_crlf_only(&text);
    let physical: Vec<&str> = text.split("\r\n").filter(|line| !line.is_empty()).collect();
    assert!(physical.len() > 6);
    for line in &physical {
        assert!(
            line.len() <= 75,
            "physical line is {} bytes: {line:?}",
            line.len()
        );
    }
    // Folding is signaled by leading spaces on continuation lines.
    assert!(physical.iter().skip(1).any(|line| line.starts_with(' ')));
    // Content survives unfolding (including multibyte characters across folds).
    let parsed = VCard::parse(&text).expect("round trip parses");
    assert_eq!(parsed.note.as_deref(), Some(long_note.as_str()));
    assert_eq!(parsed.formatted_name, "N".repeat(180));
    assert_eq!(parsed, card);
}

#[test]
fn custom_properties_and_first_value_wins() {
    let text = concat!(
        "BEGIN:VCARD\n",
        "VERSION:4.0\n",
        "FN:First Name\n",
        "FN:Second Name\n",
        "X-EMPTY:\n",
        "X-PROP;X-NOTE=\"a, b; c: d\":raw value\n",
        "END:VCARD\n"
    );
    let card = VCard::parse(text).expect("vcard parses");
    assert_eq!(card.formatted_name, "First Name");
    assert_eq!(
        card.custom,
        vec![
            Property {
                name: "X-EMPTY".to_string(),
                params: vec![],
                value: "".to_string(),
            },
            Property {
                name: "X-PROP".to_string(),
                params: vec![("X-NOTE".to_string(), "a, b; c: d".to_string())],
                value: "raw value".to_string(),
            },
        ]
    );
    let out = card.to_vcard();
    assert!(out.contains("X-EMPTY:\r\n"));
    assert!(out.contains("X-PROP;X-NOTE=\"a, b; c: d\":raw value\r\n"));
    assert_eq!(VCard::parse(&out).expect("round trip parses"), card);
}

#[test]
fn repeated_type_parameters_merge_and_other_params_are_ignored_for_known_fields() {
    let text = concat!(
        "BEGIN:VCARD\n",
        "VERSION:4.0\n",
        "FN:Types\n",
        "EMAIL;TYPE=WORK;TYPE=\"HOME,INTERNET\";X-OTHER=ignored:a@example.com\n",
        "TEL;VOICE;CELL:+1-555-0100\n",
        "END:VCARD\n"
    );
    let card = VCard::parse(text).expect("vcard parses");
    assert_eq!(
        card.emails[0],
        TypedValue {
            value: "a@example.com".to_string(),
            types: vec![
                "WORK".to_string(),
                "HOME".to_string(),
                "INTERNET".to_string()
            ],
        }
    );
    assert_eq!(
        card.phones[0],
        TypedValue {
            value: "+1-555-0100".to_string(),
            types: vec!["VOICE".to_string(), "CELL".to_string()],
        }
    );
    let out = card.to_vcard();
    assert!(out.contains("EMAIL;TYPE=WORK,HOME,INTERNET:a@example.com\r\n"));
    assert!(out.contains("TEL;TYPE=VOICE,CELL:+1-555-0100\r\n"));
    assert!(!out.contains("X-OTHER"));
    assert_eq!(VCard::parse(&out).expect("round trip parses"), card);
}

#[test]
fn control_characters_in_custom_properties_are_replaced_with_spaces() {
    let mut card = VCard::new("Control Test");
    card.custom.push(Property {
        name: "X-PROP\r\n".to_string(),
        params: vec![("X-NOTE".to_string(), "a\r\nb\tc\0".to_string())],
        value: "line1\r\nline2\tvalue\u{000b}".to_string(),
    });
    let text = card.to_vcard();
    assert_crlf_only(&text);
    assert!(!text.contains('\0'));
    assert!(!text.contains('\t'));
    assert!(!text.contains('\u{000b}'));
    let unfolded = text.replace("\r\n ", "");
    assert!(unfolded.contains("X-PROP ;X-NOTE=\"a b c \":line1 line2 value \r\n"));
    let parsed = VCard::parse(&text).expect("sanitized output parses");
    assert_eq!(parsed.custom.len(), 1);
    assert_eq!(parsed.custom[0].params[0].1, "a b c ");
    assert_eq!(parsed.custom[0].value, "line1 line2 value ");
}

#[test]
fn error_missing_begin_end_and_empty() {
    assert_eq!(VCard::parse(""), Err(VCardError::MissingBegin));
    assert_eq!(
        VCard::parse("FN:No Begin\nEND:VCARD\n"),
        Err(VCardError::MissingBegin)
    );
    assert_eq!(
        VCard::parse("VERSION:4.0\nFN:No Begin\nEND:VCARD\n"),
        Err(VCardError::MissingBegin)
    );
    assert_eq!(
        VCard::parse("BEGIN:VCARD\nVERSION:4.0\nFN:No End\n"),
        Err(VCardError::MissingEnd)
    );
    assert_eq!(VCard::parse("BEGIN:VCARD\n"), Err(VCardError::MissingEnd));
}

#[test]
fn error_version_and_formatted_name() {
    assert_eq!(
        VCard::parse("BEGIN:VCARD\nFN:No Version\nEND:VCARD\n"),
        Err(VCardError::MissingVersion)
    );
    assert_eq!(
        VCard::parse("BEGIN:VCARD\nVERSION:2.1\nFN:Old\nEND:VCARD\n"),
        Err(VCardError::UnsupportedVersion("2.1".to_string()))
    );
    assert_eq!(
        VCard::parse("BEGIN:VCARD\nVERSION:4.0\nN:Doe;John;;;\nEND:VCARD\n"),
        Err(VCardError::MissingFormattedName)
    );
    // Unsupported version wins over a missing FN.
    assert_eq!(
        VCard::parse("BEGIN:VCARD\nVERSION:5.0\nEND:VCARD\n"),
        Err(VCardError::UnsupportedVersion("5.0".to_string()))
    );
}

#[test]
fn error_malformed_lines_and_multiple_cards() {
    let no_colon = "BEGIN:VCARD\nVERSION:4.0\nTHIS IS NOT A PROPERTY\nFN:X\nEND:VCARD\n";
    assert!(matches!(
        VCard::parse(no_colon),
        Err(VCardError::MalformedLine(_))
    ));
    let leading_continuation = " folded first\nBEGIN:VCARD\nVERSION:4.0\nFN:X\nEND:VCARD\n";
    assert!(matches!(
        VCard::parse(leading_continuation),
        Err(VCardError::MalformedLine(_))
    ));
    let nested = "BEGIN:VCARD\nVERSION:4.0\nFN:X\nBEGIN:VCARD\nEND:VCARD\n";
    assert!(matches!(
        VCard::parse(nested),
        Err(VCardError::MalformedLine(_))
    ));
    let two_cards = concat!(
        "BEGIN:VCARD\nVERSION:4.0\nFN:One\nEND:VCARD\n",
        "BEGIN:VCARD\nVERSION:4.0\nFN:Two\nEND:VCARD\n"
    );
    assert!(matches!(
        VCard::parse(two_cards),
        Err(VCardError::MalformedLine(_))
    ));
    let trailing = "BEGIN:VCARD\nVERSION:4.0\nFN:X\nEND:VCARD\njunk\n";
    assert_eq!(VCard::parse(trailing), Err(VCardError::MissingEnd));
    // A content line without a colon is rejected even when it looks like a component.
    let bad_end = "BEGIN:VCARD\nVERSION:4.0\nFN:X\nEND:VCARD extra\nEND:VCARD\n";
    assert!(matches!(
        VCard::parse(bad_end),
        Err(VCardError::MalformedLine(_))
    ));
}

#[test]
fn escaped_semicolons_and_commas_round_trip_in_text_fields() {
    let mut card = VCard::new("Doe, John; Jr.");
    card.title = Some("Head of R\\D; Labs, Inc.".to_string());
    card.note = Some("line1\nline2; with, punctuation\\ end".to_string());
    let text = card.to_vcard();
    assert!(text.contains("FN:Doe\\, John\\; Jr.\r\n"));
    assert!(text.contains("TITLE:Head of R\\\\D\\; Labs\\, Inc.\r\n"));
    assert!(text.contains("NOTE:line1\\nline2\\; with\\, punctuation\\\\ end\r\n"));
    let parsed = VCard::parse(&text).expect("round trip parses");
    assert_eq!(parsed, card);
}

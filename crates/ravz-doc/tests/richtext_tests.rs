use ravz_doc::richtext::*;

#[test]
fn normalizes_empty_adjacent_and_mark_ordering() {
    let mut marks_a = MarkSet::new();
    marks_a.insert(Mark::Italic).unwrap();
    marks_a.insert(Mark::Bold).unwrap();

    let mut marks_b = MarkSet::new();
    marks_b.insert(Mark::Bold).unwrap();
    marks_b.insert(Mark::Italic).unwrap();
    assert_eq!(marks_a, marks_b);

    let rt = RichText::from_segments(vec![
        InlineSegment::Text {
            text: String::new(),
            marks: MarkSet::new(),
        },
        InlineSegment::Text {
            text: "Hel".to_owned(),
            marks: marks_a,
        },
        InlineSegment::Text {
            text: "lo".to_owned(),
            marks: marks_b,
        },
    ])
    .unwrap();

    assert!(rt.is_normalized());
    assert_eq!(rt.segments().len(), 1);
    assert_eq!(rt.to_plain_text(), "Hello");
}

#[test]
fn overlapping_marks_split_merge_and_link_replacement() {
    let mut rt = RichText::plain("Hello world");
    rt.apply_mark(0, 8, Mark::Bold).unwrap();
    rt.apply_mark(3, 11, Mark::Italic).unwrap();
    assert!(rt.is_normalized());
    assert_eq!(rt.segments().len(), 3); // "Hel"[B], "lo wo"[B,I], "rld"[I]

    let link1 = Mark::link("https://ravz.dev/one", None).unwrap();
    let link2 = Mark::link("https://ravz.dev/two", Some("Two".to_owned())).unwrap();
    rt.apply_mark(0, 5, link1).unwrap();
    rt.apply_mark(0, 5, link2).unwrap();

    let (left, right) = rt.split_at(5).unwrap();
    assert_eq!(left.to_plain_text(), "Hello");
    assert_eq!(right.to_plain_text(), " world");
    if let InlineSegment::Text { marks, .. } = &left.segments()[0] {
        assert_eq!(marks.link(), Some(("https://ravz.dev/two", Some("Two"))));
    } else {
        panic!("expected text segment");
    }

    let mut merged = left;
    merged.append(&right);
    merged.remove_mark(0, 5, MarkKind::Link).unwrap();
    merged.remove_mark(0, 11, MarkKind::Bold).unwrap();
    merged.remove_mark(0, 11, MarkKind::Italic).unwrap();
    assert_eq!(merged, RichText::plain("Hello world"));
}

#[test]
fn utf8_utf16_mapping_handles_arabic_bidi_emoji_zwj_and_rejects_surrogate_split() {
    // Mixed ASCII + Arabic ("مرحبا") + ZWJ family emoji ("👨‍👩‍👧‍👦") + Flag ("🇪🇬")
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    let flag = "\u{1F1EA}\u{1F1EC}";
    let sample = format!("Hi مرحبا {family}{flag}!");
    assert_eq!(family.len(), 25);
    assert_eq!(utf16_len(family), 11);

    let rt = RichText::plain(&sample);

    // Verify round-trip at every valid UTF-8 char boundary.
    for (byte_idx, _) in sample.char_indices() {
        let u16_idx = rt.utf8_to_utf16(byte_idx).unwrap();
        let round_trip = rt.utf16_to_utf8(u16_idx).unwrap();
        assert_eq!(round_trip, byte_idx);
    }
    assert_eq!(rt.utf16_to_utf8(rt.len_utf16()).unwrap(), rt.len_utf8());

    // Find UTF-16 start of the family emoji (`\u{1F468}` takes 2 UTF-16 code units).
    let family_byte_start = sample.find(family).unwrap();
    let family_u16_start = rt.utf8_to_utf16(family_byte_start).unwrap();
    let err = rt.utf16_to_utf8(family_u16_start + 1).unwrap_err();
    assert_eq!(err.code(), "TXT-INVALID-UTF16-OFFSET");

    // Mid-UTF-8 byte offset inside Arabic 'م' (2-byte UTF-8) must fail with TXT-INVALID-UTF8-BOUNDARY.
    let arabic_start = sample.find('م').unwrap();
    let utf8_err = rt.utf8_to_utf16(arabic_start + 1).unwrap_err();
    assert_eq!(utf8_err.code(), "TXT-INVALID-UTF8-BOUNDARY");
}

#[test]
fn inline_node_and_hard_break_offset_parity() {
    let mut attrs = InlineAttrs::new();
    attrs.insert(
        "userId".to_owned(),
        InlineAttrValue::String("u_42".to_owned()),
    );
    let rt = RichText::from_segments(vec![
        InlineSegment::Text {
            text: "Hi ".to_owned(),
            marks: MarkSet::new(),
        },
        InlineSegment::InlineNode {
            kind: "mention".to_owned(),
            attrs,
            marks: MarkSet::new(),
        },
        InlineSegment::HardBreak,
        InlineSegment::Text {
            text: "😀".to_owned(),
            marks: MarkSet::new(),
        },
    ])
    .unwrap();

    // "Hi " (3 u8, 3 u16) + InlineNode (3 u8, 1 u16) + HardBreak (1 u8, 1 u16) + "😀" (4 u8, 2 u16)
    assert_eq!(rt.len_utf8(), 11);
    assert_eq!(rt.len_utf16(), 7);
    assert_eq!(rt.utf8_to_utf16(3).unwrap(), 3);
    assert_eq!(rt.utf8_to_utf16(6).unwrap(), 4);
    assert_eq!(rt.utf8_to_utf16(7).unwrap(), 5);
    assert_eq!(rt.utf8_to_utf16(11).unwrap(), 7);
    assert_eq!(rt.utf16_to_utf8(4).unwrap(), 6);
    assert_eq!(rt.utf16_to_utf8(5).unwrap(), 7);

    // Splitting inside the 3-byte InlineNode replacement range is rejected.
    assert_eq!(
        rt.split_at(4).unwrap_err().code(),
        "TXT-INVALID-UTF8-BOUNDARY"
    );
}

#[test]
fn grapheme_scanner_handles_zwj_emoji_regional_flags_and_arabic_diacritics() {
    // 1. Family ZWJ emoji is 1 extended grapheme cluster (25 UTF-8 bytes)
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    assert_eq!(grapheme_boundaries(family), vec![0, 25]);
    assert_eq!(grapheme_count(family), 1);
    assert_eq!(next_grapheme_boundary(family, 0).unwrap(), Some(25));
    assert_eq!(prev_grapheme_boundary(family, 25).unwrap(), Some(0));
    // Mid-cluster char boundary (after first man emoji = 4 bytes) is NOT a grapheme boundary.
    assert!(!is_grapheme_boundary(family, 4).unwrap());
    assert_eq!(
        ensure_grapheme_boundary(family, 4).unwrap_err().code(),
        "TXT-GRAPHEME-BOUNDARY"
    );
    // Prev/next from mid-cluster snaps to enclosing cluster start/end.
    assert_eq!(prev_grapheme_boundary(family, 4).unwrap(), Some(0));
    assert_eq!(next_grapheme_boundary(family, 4).unwrap(), Some(25));

    // 2. Two adjacent flags (🇪🇬🇸🇦) form 2 distinct clusters of 8 bytes each.
    let two_flags = "\u{1F1EA}\u{1F1EC}\u{1F1F8}\u{1F1E6}";
    assert_eq!(grapheme_boundaries(two_flags), vec![0, 8, 16]);
    assert_eq!(grapheme_count(two_flags), 2);

    // 3. Arabic with tashkeel ("مُحَمَّد"): 4 clusters ("مُ", "حَ", "مَّ", "د")
    let arabic = "م\u{064F}ح\u{064E}م\u{0651}\u{064E}د";
    assert_eq!(grapheme_boundaries(arabic), vec![0, 4, 8, 14, 16]);
    assert_eq!(grapheme_count(arabic), 4);

    // 4. CRLF is 1 cluster
    assert_eq!(grapheme_boundaries("\r\n"), vec![0, 2]);
}

#[test]
fn url_allowlist_rejects_scriptable_and_malformed_schemes() {
    assert_eq!(
        validate_safe_url("  https://ravz.dev/docs?q=1 ").unwrap(),
        "https://ravz.dev/docs?q=1"
    );
    assert_eq!(
        validate_safe_url("mailto:eng@ravz.dev").unwrap(),
        "mailto:eng@ravz.dev"
    );
    assert_eq!(
        validate_safe_url("/assets/hero.png").unwrap(),
        "/assets/hero.png"
    );
    assert_eq!(validate_safe_url("#intro").unwrap(), "#intro");

    for unsafe_uri in [
        "",
        "   ",
        "javascript:alert(1)",
        "  JaVaScRiPt:alert(document.cookie) ",
        "java\tscript:alert(1)",
        "vbscript:msgbox(1)",
        "data:text/html,<script>alert(1)</script>",
        "DATA:TEXT/HTML;base64,PHNjcmlwdD4=",
        "//evil.example.com/payload.js",
        "ftp://files.example.com/a.zip",
        "https://",
    ] {
        let err = validate_safe_url(unsafe_uri).unwrap_err();
        assert_eq!(
            err.code(),
            "TXT-UNSAFE-URL",
            "URI should fail: {unsafe_uri:?}"
        );
    }
}

#[test]
fn covers_remaining_txt_error_codes() {
    let mut rt = RichText::plain("Hello");
    assert_eq!(
        rt.delete_range(4, 2).unwrap_err().code(),
        "TXT-RANGE-OUT-OF-BOUNDS"
    );
    assert_eq!(
        rt.apply_mark(0, 99, Mark::Bold).unwrap_err().code(),
        "TXT-RANGE-OUT-OF-BOUNDS"
    );

    let bad_node = InlineSegment::InlineNode {
        kind: "   ".to_owned(),
        attrs: InlineAttrs::new(),
        marks: MarkSet::new(),
    };
    assert_eq!(
        RichText::from_segments(vec![bad_node]).unwrap_err().code(),
        "TXT-INVALID-INLINE-NODE"
    );

    rt.apply_mark(0, 5, Mark::Bold).unwrap();
    assert_eq!(
        rt.validate_plain_text_only().unwrap_err().code(),
        "TXT-PLAIN-TEXT-VIOLATION"
    );
}

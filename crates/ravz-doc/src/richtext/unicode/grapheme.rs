use crate::richtext::error::RichTextError;

use super::utf16::validate_utf8_boundary;

/// UAX #29-aligned grapheme cluster break category for pure-`std` extended grapheme scanning.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GraphemeCat {
    Cr,
    Lf,
    Control,
    Extend,
    Zwj,
    RegionalIndicator,
    Prepend,
    SpacingMark,
    HangulL,
    HangulV,
    HangulT,
    HangulLv,
    HangulLvt,
    ExtendedPictographic,
    Other,
}

fn classify_char(ch: char) -> GraphemeCat {
    let u = ch as u32;
    match u {
        0x000D => GraphemeCat::Cr,
        0x000A => GraphemeCat::Lf,
        0x200D => GraphemeCat::Zwj,
        0x1F1E6..=0x1F1FF => GraphemeCat::RegionalIndicator,

        // Control & Line/Paragraph/BiDi format controls (excluding ZWJ 200D and ZWNJ 200C)
        0x0000..=0x001F
        | 0x007F..=0x009F
        | 0x00AD
        | 0x061C
        | 0x180E
        | 0x200B
        | 0x200E..=0x200F
        | 0x2028..=0x202E
        | 0x2060..=0x206F
        | 0xFEFF
        | 0xFFF0..=0xFFFB => GraphemeCat::Control,

        // Prepend marks (Arabic subtending marks, Syriac, etc.)
        0x0600..=0x0605 | 0x06DD | 0x070F | 0x0890..=0x0891 | 0x08E2 => GraphemeCat::Prepend,

        // Hangul Jamo & precomposed syllables (GB6, GB7, GB8)
        0x1100..=0x115F | 0xA960..=0xA97C => GraphemeCat::HangulL,
        0x1160..=0x11A7 | 0xD7B0..=0xD7C6 => GraphemeCat::HangulV,
        0x11A8..=0x11FF | 0xD7CB..=0xD7FB => GraphemeCat::HangulT,
        0xAC00..=0xD7A3 => {
            if (u - 0xAC00) % 28 == 0 {
                GraphemeCat::HangulLv
            } else {
                GraphemeCat::HangulLvt
            }
        }

        // Extend: ZWNJ, Combining Diacritics, Arabic Tashkeel & Quranic marks, Hebrew,
        // Syriac, Indic non-spacing marks, Variation Selectors, Emoji Skin-Tone Modifiers,
        // Keycap Enclosing mark, and Emoji Tag characters.
        0x200C
        | 0x0300..=0x036F
        | 0x0483..=0x0489
        | 0x0591..=0x05BD
        | 0x05BF
        | 0x05C1..=0x05C2
        | 0x05C4..=0x05C5
        | 0x05C7
        | 0x0610..=0x061A
        | 0x064B..=0x065F
        | 0x0670
        | 0x06D6..=0x06DC
        | 0x06DF..=0x06E4
        | 0x06E7..=0x06E8
        | 0x06EA..=0x06ED
        | 0x0711
        | 0x0730..=0x074A
        | 0x07A6..=0x07B0
        | 0x07EB..=0x07F3
        | 0x0816..=0x0819
        | 0x081B..=0x0823
        | 0x0825..=0x0827
        | 0x0829..=0x082D
        | 0x0859..=0x085B
        | 0x0898..=0x089F
        | 0x08CA..=0x08E1
        | 0x08E3..=0x08FF
        | 0x0900..=0x0902
        | 0x093A
        | 0x093C
        | 0x0941..=0x0948
        | 0x094D
        | 0x0951..=0x0957
        | 0x0962..=0x0963
        | 0x0E31
        | 0x0E34..=0x0E3A
        | 0x0E47..=0x0E4E
        | 0x1AB0..=0x1AFF
        | 0x1DC0..=0x1DFF
        | 0x20D0..=0x20FF
        | 0x302A..=0x302F
        | 0x3099..=0x309A
        | 0xFE00..=0xFE0F
        | 0xFE20..=0xFE2F
        | 0x1F3FB..=0x1F3FF
        | 0xE0020..=0xE007F
        | 0xE0100..=0xE01EF => GraphemeCat::Extend,

        // SpacingMark (Indic / Brahmic vowel signs, etc.)
        0x0903 | 0x093B | 0x093E..=0x0940 | 0x0949..=0x094C | 0x094E..=0x094F | 0x0982..=0x0983 => {
            GraphemeCat::SpacingMark
        }

        // Extended Pictographic (Emoji base symbols & pictographs for GB11 ZWJ sequences)
        0x00A9
        | 0x00AE
        | 0x203C
        | 0x2049
        | 0x2122
        | 0x2139
        | 0x2194..=0x2199
        | 0x21A9..=0x21AA
        | 0x231A..=0x231B
        | 0x2328
        | 0x23CF
        | 0x23E9..=0x23F3
        | 0x23F8..=0x23FA
        | 0x24C2
        | 0x25AA..=0x25AB
        | 0x25B6
        | 0x25C0
        | 0x25FB..=0x25FE
        | 0x2600..=0x27BF
        | 0x2934..=0x2935
        | 0x2B05..=0x2B07
        | 0x2B1B..=0x2B1C
        | 0x2B50
        | 0x2B55
        | 0x3030
        | 0x303D
        | 0x3297
        | 0x3299
        | 0x1F000..=0x1F19A
        | 0x1F200..=0x1F3FA
        | 0x1F400..=0x1FAFF => GraphemeCat::ExtendedPictographic,

        _ => GraphemeCat::Other,
    }
}

/// Returns all extended grapheme cluster UTF-8 byte boundary offsets in `s`,
/// always starting with `0` and ending with `s.len()` (for non-empty strings, `[0, ..., s.len()]`;
/// for empty strings, `[0]`).
#[must_use]
pub fn grapheme_boundaries(s: &str) -> Vec<usize> {
    let mut boundaries = Vec::new();
    boundaries.push(0);
    if s.is_empty() {
        return boundaries;
    }

    let mut chars = s.char_indices();
    let Some((_, first_ch)) = chars.next() else {
        return boundaries;
    };

    let mut prev = classify_char(first_ch);
    let mut ext_pic_chain = prev == GraphemeCat::ExtendedPictographic;
    let mut zwj_after_ext_pic = false;
    let mut ri_odd = prev == GraphemeCat::RegionalIndicator;

    for (byte_idx, ch) in chars {
        let curr = classify_char(ch);

        let should_break = match (prev, curr) {
            // GB3: CR × LF
            (GraphemeCat::Cr, GraphemeCat::Lf) => false,
            // GB4: (Control | CR | LF) ÷
            (GraphemeCat::Cr | GraphemeCat::Lf | GraphemeCat::Control, _) => true,
            // GB5: ÷ (Control | CR | LF)
            (_, GraphemeCat::Cr | GraphemeCat::Lf | GraphemeCat::Control) => true,
            // GB6: L × (L | V | LV | LVT)
            (
                GraphemeCat::HangulL,
                GraphemeCat::HangulL
                | GraphemeCat::HangulV
                | GraphemeCat::HangulLv
                | GraphemeCat::HangulLvt,
            ) => false,
            // GB7: (LV | V) × (V | T)
            (
                GraphemeCat::HangulLv | GraphemeCat::HangulV,
                GraphemeCat::HangulV | GraphemeCat::HangulT,
            ) => false,
            // GB8: (LVT | T) × T
            (GraphemeCat::HangulLvt | GraphemeCat::HangulT, GraphemeCat::HangulT) => false,
            // GB9: × (Extend | ZWJ)
            (_, GraphemeCat::Extend | GraphemeCat::Zwj) => false,
            // GB9a: × SpacingMark
            (_, GraphemeCat::SpacingMark) => false,
            // GB9b: Prepend ×
            (GraphemeCat::Prepend, _) => false,
            // GB11: ExtPic Extend* ZWJ × ExtPic
            (GraphemeCat::Zwj, GraphemeCat::ExtendedPictographic) if zwj_after_ext_pic => false,
            // GB12 / GB13: sot (RI RI)* RI × RI
            (GraphemeCat::RegionalIndicator, GraphemeCat::RegionalIndicator) if ri_odd => false,
            // GB999: Any ÷ Any
            _ => true,
        };

        if should_break {
            boundaries.push(byte_idx);
            ext_pic_chain = curr == GraphemeCat::ExtendedPictographic;
            zwj_after_ext_pic = false;
            ri_odd = curr == GraphemeCat::RegionalIndicator;
        } else {
            match curr {
                GraphemeCat::Extend => {
                    // Preserve `ext_pic_chain` across Extend*; clear `zwj_after_ext_pic`.
                    zwj_after_ext_pic = false;
                    ri_odd = false;
                }
                GraphemeCat::Zwj => {
                    zwj_after_ext_pic = ext_pic_chain;
                    ri_odd = false;
                }
                GraphemeCat::ExtendedPictographic => {
                    ext_pic_chain = true;
                    zwj_after_ext_pic = false;
                    ri_odd = false;
                }
                GraphemeCat::RegionalIndicator => {
                    ri_odd = !ri_odd;
                    ext_pic_chain = false;
                    zwj_after_ext_pic = false;
                }
                _ => {
                    ext_pic_chain = false;
                    zwj_after_ext_pic = false;
                    ri_odd = false;
                }
            }
        }

        prev = curr;
    }

    boundaries.push(s.len());
    boundaries
}

/// Returns the number of extended grapheme clusters in `s`.
#[must_use]
pub fn grapheme_count(s: &str) -> usize {
    if s.is_empty() {
        0
    } else {
        grapheme_boundaries(s).len().saturating_sub(1)
    }
}

/// Checks whether `byte_offset` lies on an extended grapheme boundary in `s`.
///
/// Returns `Err(TXT-INVALID-UTF8-BOUNDARY)` if `byte_offset` is not even a UTF-8 `char` boundary.
pub fn is_grapheme_boundary(s: &str, byte_offset: usize) -> Result<bool, RichTextError> {
    validate_utf8_boundary(s, byte_offset)?;
    let bounds = grapheme_boundaries(s);
    Ok(bounds.binary_search(&byte_offset).is_ok())
}

/// Ensures `byte_offset` lies on an extended grapheme boundary, returning `TXT-GRAPHEME-BOUNDARY`
/// if it splits a grapheme cluster (or `TXT-INVALID-UTF8-BOUNDARY` if mid-code-point).
pub fn ensure_grapheme_boundary(s: &str, byte_offset: usize) -> Result<(), RichTextError> {
    if !is_grapheme_boundary(s, byte_offset)? {
        return Err(RichTextError::GraphemeBoundary {
            offset: byte_offset,
            len: s.len(),
        });
    }
    Ok(())
}

/// Returns the previous extended grapheme cluster boundary strictly before `byte_offset`,
/// or `Ok(None)` when `byte_offset == 0`.
///
/// If `byte_offset` falls inside a multi-code-point grapheme cluster (on a valid `char` boundary),
/// returns the start boundary of that enclosing cluster so cursor/backspace snaps safely.
pub fn prev_grapheme_boundary(s: &str, byte_offset: usize) -> Result<Option<usize>, RichTextError> {
    validate_utf8_boundary(s, byte_offset)?;
    if byte_offset == 0 {
        return Ok(None);
    }
    let bounds = grapheme_boundaries(s);
    match bounds.binary_search(&byte_offset) {
        Ok(idx) => Ok(idx
            .checked_sub(1)
            .and_then(|prev_i| bounds.get(prev_i).copied())),
        Err(insert_idx) => Ok(insert_idx
            .checked_sub(1)
            .and_then(|prev_i| bounds.get(prev_i).copied())),
    }
}

/// Returns the next extended grapheme cluster boundary strictly after `byte_offset`,
/// or `Ok(None)` when `byte_offset == s.len()`.
///
/// If `byte_offset` falls inside a multi-code-point grapheme cluster (on a valid `char` boundary),
/// returns the end boundary of that enclosing cluster so forward cursor movement never lands mid-cluster.
pub fn next_grapheme_boundary(s: &str, byte_offset: usize) -> Result<Option<usize>, RichTextError> {
    validate_utf8_boundary(s, byte_offset)?;
    if byte_offset == s.len() {
        return Ok(None);
    }
    let bounds = grapheme_boundaries(s);
    match bounds.binary_search(&byte_offset) {
        Ok(idx) => Ok(bounds.get(idx + 1).copied()),
        Err(insert_idx) => Ok(bounds.get(insert_idx).copied()),
    }
}

use crate::richtext::error::RichTextError;

/// Verifies that `byte_offset` lies on a valid UTF-8 `char` boundary of `s` (`0..=s.len()`).
pub fn validate_utf8_boundary(s: &str, byte_offset: usize) -> Result<(), RichTextError> {
    if byte_offset > s.len() || !s.is_char_boundary(byte_offset) {
        return Err(RichTextError::InvalidUtf8Boundary {
            offset: byte_offset,
            len: s.len(),
        });
    }
    Ok(())
}

/// Computes the total length of `s` in UTF-16 code units without allocating.
#[must_use]
pub fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// Converts a canonical UTF-8 byte offset in `s` into a UTF-16 code-unit offset.
///
/// Returns `TXT-INVALID-UTF8-BOUNDARY` if `byte_offset` is out of bounds or mid-code-point.
pub fn utf8_to_utf16_offset(s: &str, byte_offset: usize) -> Result<usize, RichTextError> {
    validate_utf8_boundary(s, byte_offset)?;
    let prefix = s
        .get(..byte_offset)
        .ok_or(RichTextError::InvalidUtf8Boundary {
            offset: byte_offset,
            len: s.len(),
        })?;
    Ok(utf16_len(prefix))
}

/// Converts a UTF-16 code-unit offset into a canonical UTF-8 byte offset in `s`.
///
/// Returns `TXT-INVALID-UTF16-OFFSET` if `utf16_offset` exceeds the UTF-16 length of `s` or
/// lands inside a surrogate pair (e.g. offset `1` inside a 2-unit astral Emoji).
pub fn utf16_to_utf8_offset(s: &str, utf16_offset: usize) -> Result<usize, RichTextError> {
    let mut cur_utf16 = 0usize;
    let mut cur_utf8 = 0usize;

    for ch in s.chars() {
        if cur_utf16 == utf16_offset {
            return Ok(cur_utf8);
        }
        let w16 = ch.len_utf16();
        if cur_utf16 + w16 > utf16_offset {
            let total_utf16 =
                cur_utf16 + w16 + s.get(cur_utf8 + ch.len_utf8()..).map_or(0, utf16_len);
            return Err(RichTextError::InvalidUtf16Offset {
                utf16_offset,
                utf16_len: total_utf16,
            });
        }
        cur_utf16 += w16;
        cur_utf8 += ch.len_utf8();
    }

    if cur_utf16 == utf16_offset {
        Ok(cur_utf8)
    } else {
        Err(RichTextError::InvalidUtf16Offset {
            utf16_offset,
            utf16_len: cur_utf16,
        })
    }
}

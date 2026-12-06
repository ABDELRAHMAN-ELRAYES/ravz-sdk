//! Bounded, strictly linear-time `O(W)` non-backtracking input-rule matcher and contribution
//! specification (`Phase 5 §9.4`, hypothesis `H-X5`, `ADR-X02`).
//!
//! No `regex` crate or host-language regular-expression engine is ever invoked. Matching inspects
//! at most the `max_pattern_window` (`128`) characters immediately preceding the collapsed caret,
//! never fires inside `TextCapability::PlainText` (`core.code_block`) or during IME composition,
//! and produces a standard undoable [`TransactionPlan`].

use ravz_doc::kernel::{Operation, Selection, TextPosition, TransactionPlan};
use ravz_doc::richtext::{InlineAttrValue, InlineAttrs, InlineSegment, Mark, MarkSet};
use ravz_doc::{codes, BlockTypeId, ChildConversionPolicy, PropertyMap, TextCapability};
use ravz_editor::EditorState;

use crate::contributions::schema::validate_namespaced_contribution_id;
use crate::diagnostics::ExtDiag;
use crate::limits::ExtensionLimits;

/// Allowed single-character classes inside `InlineDelimited` captures (`§9.4`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CaptureCharClass {
    NonWhitespace,
    AsciiIdent,
    AnyLineChar,
}

impl CaptureCharClass {
    #[must_use]
    pub fn matches(self, ch: char) -> bool {
        match self {
            Self::NonWhitespace => !ch.is_whitespace(),
            Self::AsciiIdent => ch.is_ascii_alphanumeric() || ch == '_' || ch == '-',
            Self::AnyLineChar => ch != '\n' && ch != '\r',
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NonWhitespace => "non_whitespace",
            Self::AsciiIdent => "ascii_ident",
            Self::AnyLineChar => "any_line",
        }
    }
}

/// Thompson-style `O(window * pattern_items)` linear-time non-backtracking pattern (`§9.4`).
///
/// Rejects nested quantifiers, backreferences, lookaround, groups, and alternation at registration
/// (`EXT-008` / `LIM-EXT-PATTERN`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LinearPattern {
    raw: String,
    anchored_start: bool,
    items: Vec<PatItem>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct PatItem {
    set: PatCharSet,
    quant: PatQuant,
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum PatCharSet {
    AnyNonNewline,
    Lit(char),
    Class {
        negate: bool,
        ranges: Vec<(char, char)>,
    },
}

impl PatCharSet {
    fn matches(&self, c: char) -> bool {
        match self {
            Self::AnyNonNewline => c != '\n' && c != '\r',
            Self::Lit(l) => *l == c,
            Self::Class { negate, ranges } => {
                ranges.iter().any(|(lo, hi)| *lo <= c && c <= *hi) != *negate
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PatQuant {
    One,
    Opt,
    Star,
    Plus,
}

/// Byte span matched immediately before `before_caret.len()`, plus exact NFA simulation step count.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LinearMatch {
    pub start_byte: usize,
    pub end_byte: usize,
}

impl LinearPattern {
    pub fn parse(raw: &str, ext_id: &str, limits: &ExtensionLimits) -> Result<Self, ExtDiag> {
        if raw.is_empty() {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                "linear pattern cannot be empty",
            ));
        }
        if raw.len() > limits.max_pattern_bytes {
            return Err(ExtDiag::error(
                codes::LIM_EXT_PATTERN,
                ext_id,
                format!(
                    "pattern length {} exceeds max_pattern_bytes {}",
                    raw.len(),
                    limits.max_pattern_bytes
                ),
            ));
        }
        let chars: Vec<char> = raw.chars().collect();
        let mut i = 0;
        let anchored_start = chars.first() == Some(&'^');
        if anchored_start {
            i = 1;
        }
        let mut items = Vec::new();
        while i < chars.len() {
            let set = match chars[i] {
                '.' => {
                    i += 1;
                    PatCharSet::AnyNonNewline
                }
                '\\' => {
                    let next = *chars.get(i + 1).ok_or_else(|| {
                        ExtDiag::error(codes::EXT_008, ext_id, "dangling backslash in pattern")
                    })?;
                    if next.is_ascii_digit() {
                        return Err(ExtDiag::error(
                            codes::EXT_008,
                            ext_id,
                            "backreferences (\\1..\\9) are forbidden in linear patterns",
                        ));
                    }
                    i += 2;
                    PatCharSet::Lit(next)
                }
                '[' => {
                    i += 1;
                    let negate = chars.get(i) == Some(&'^');
                    if negate {
                        i += 1;
                    }
                    let mut ranges = Vec::new();
                    loop {
                        let c = *chars.get(i).ok_or_else(|| {
                            ExtDiag::error(
                                codes::EXT_008,
                                ext_id,
                                "unterminated character class in pattern",
                            )
                        })?;
                        if c == ']' {
                            i += 1;
                            break;
                        }
                        let (lo, adv) = if c == '\\' {
                            let esc = *chars.get(i + 1).ok_or_else(|| {
                                ExtDiag::error(codes::EXT_008, ext_id, "dangling escape in class")
                            })?;
                            (esc, 2)
                        } else {
                            (c, 1)
                        };
                        i += adv;
                        if chars.get(i) == Some(&'-') && chars.get(i + 1).is_some_and(|x| *x != ']')
                        {
                            let hi = chars[i + 1];
                            if hi < lo {
                                return Err(ExtDiag::error(
                                    codes::EXT_008,
                                    ext_id,
                                    "inverted character class range",
                                ));
                            }
                            ranges.push((lo, hi));
                            i += 2;
                        } else {
                            ranges.push((lo, lo));
                        }
                        if ranges.len() > 16 {
                            return Err(ExtDiag::error(
                                codes::LIM_EXT_PATTERN,
                                ext_id,
                                "character class exceeds 16 ranges",
                            ));
                        }
                    }
                    if ranges.is_empty() {
                        return Err(ExtDiag::error(codes::EXT_008, ext_id, "empty class []"));
                    }
                    PatCharSet::Class { negate, ranges }
                }
                '*' | '+' | '?' | '(' | ')' | '{' | '}' | '|' | '^' | '$' | ']' => {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        format!(
                            "unsupported metacharacter '{}' (nested quantifiers, groups, lookaround, and counted repeats are forbidden)",
                            chars[i]
                        ),
                    ));
                }
                ch => {
                    i += 1;
                    PatCharSet::Lit(ch)
                }
            };
            let quant = match chars.get(i) {
                Some('?') => {
                    i += 1;
                    PatQuant::Opt
                }
                Some('*') => {
                    i += 1;
                    PatQuant::Star
                }
                Some('+') => {
                    i += 1;
                    PatQuant::Plus
                }
                _ => PatQuant::One,
            };
            if matches!(chars.get(i), Some('?' | '*' | '+')) {
                return Err(ExtDiag::error(
                    codes::EXT_008,
                    ext_id,
                    "nested/stacked quantifiers are forbidden",
                ));
            }
            items.push(PatItem { set, quant });
            if items.len() > 32 {
                return Err(ExtDiag::error(
                    codes::LIM_EXT_PATTERN,
                    ext_id,
                    "pattern exceeds 32 items",
                ));
            }
        }
        if !items
            .iter()
            .any(|it| matches!(it.quant, PatQuant::One | PatQuant::Plus))
        {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                "pattern must match at least one character",
            ));
        }
        Ok(Self {
            raw: raw.to_owned(),
            anchored_start,
            items,
        })
    }

    #[must_use]
    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// Executes Thompson set simulation over at most `window` trailing chars of `before_caret`.
    /// Time complexity is strictly `O(min(chars, window) * items.len())` with zero backtracking!
    #[must_use]
    pub fn match_suffix(&self, before_caret: &str, window: usize) -> (Option<LinearMatch>, usize) {
        let mut win: Vec<(usize, char)> = before_caret.char_indices().rev().take(window).collect();
        win.reverse();
        let covers_start = win.first().map_or(true, |(idx, _)| *idx == 0);
        let n = self.items.len();
        let none = usize::MAX;
        let mut active = vec![none; n + 1];
        let mut steps = 0usize;

        for p in 0..=win.len() {
            if (!self.anchored_start || (p == 0 && covers_start)) && active[0] == none {
                active[0] = p;
            }
            for idx in 0..n {
                steps += 1;
                if active[idx] != none
                    && matches!(self.items[idx].quant, PatQuant::Opt | PatQuant::Star)
                {
                    active[idx + 1] = active[idx + 1].min(active[idx]);
                }
            }
            if p == win.len() {
                break;
            }
            let ch = win[p].1;
            let mut next = vec![none; n + 1];
            for idx in 0..n {
                steps += 1;
                if active[idx] == none || !self.items[idx].set.matches(ch) {
                    continue;
                }
                let st = active[idx];
                match self.items[idx].quant {
                    PatQuant::One | PatQuant::Opt => next[idx + 1] = next[idx + 1].min(st),
                    PatQuant::Star => next[idx] = next[idx].min(st),
                    PatQuant::Plus => {
                        next[idx] = next[idx].min(st);
                        next[idx + 1] = next[idx + 1].min(st);
                    }
                }
            }
            active = next;
        }

        if active[n] == none || active[n] >= win.len() {
            return (None, steps);
        }
        (
            Some(LinearMatch {
                start_byte: win[active[n]].0,
                end_byte: before_caret.len(),
            }),
            steps,
        )
    }
}

///Bounded pattern forms accepted in `ExtInputRuleSpec` (`§9.4`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum InputPattern {
    /// Matches when the entire text before the caret at block start equals `prefix` (e.g. `":::alert "`).
    BlockPrefix { prefix: String },
    /// Matches `<open><capture><close>` immediately before the caret (e.g. `"[!bug]"` or `"==warn=="`).
    InlineDelimited {
        open: String,
        close: String,
        char_class: CaptureCharClass,
        min_len: usize,
        max_len: usize,
    },
    /// Matches a bounded Thompson NFA pattern (`O(W * N)`, no backtracking).
    Linear(LinearPattern),
}

impl InputPattern {
    #[must_use]
    pub fn conflict_key(&self) -> String {
        match self {
            Self::BlockPrefix { prefix } => format!("prefix:{prefix}"),
            Self::InlineDelimited {
                open,
                close,
                char_class,
                ..
            } => format!("delim:{open}:{}:{close}", char_class.as_str()),
            Self::Linear(pat) => format!("linear:{}", pat.raw()),
        }
    }

    pub fn validate(&self, ext_id: &str, limits: &ExtensionLimits) -> Result<(), ExtDiag> {
        match self {
            Self::BlockPrefix { prefix } => {
                if prefix.is_empty() {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        "block_prefix cannot be empty",
                    ));
                }
                if prefix.len() > limits.max_pattern_bytes {
                    return Err(ExtDiag::error(
                        codes::LIM_EXT_PATTERN,
                        ext_id,
                        "block_prefix exceeds max_pattern_bytes",
                    ));
                }
                Ok(())
            }
            Self::InlineDelimited {
                open,
                close,
                min_len,
                max_len,
                ..
            } => {
                if open.is_empty() || close.is_empty() {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        "inline_delimited open/close delimiters cannot be empty",
                    ));
                }
                if open.len() + close.len() > limits.max_pattern_bytes {
                    return Err(ExtDiag::error(
                        codes::LIM_EXT_PATTERN,
                        ext_id,
                        "inline_delimited delimiters exceed max_pattern_bytes",
                    ));
                }
                if *min_len == 0 || *min_len > *max_len || *max_len > limits.max_pattern_window {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        "inline_delimited requires 1 <= min_len <= max_len <= max_pattern_window",
                    ));
                }
                Ok(())
            }
            Self::Linear(_) => Ok(()),
        }
    }

    /// Evaluates the pattern on `before_caret` in bounded `O(max_window)` steps, returning
    /// `((start_byte, end_byte, captured_text), steps)`.
    #[must_use]
    pub fn match_with_steps(
        &self,
        before_caret: &str,
        max_window: usize,
    ) -> (Option<(usize, usize, String)>, usize) {
        match self {
            Self::BlockPrefix { prefix } => {
                let steps = prefix.len().min(max_window) + 1;
                if before_caret == prefix {
                    (Some((0, prefix.len(), String::new())), steps)
                } else {
                    (None, steps)
                }
            }
            Self::InlineDelimited {
                open,
                close,
                char_class,
                min_len,
                max_len,
            } => {
                // Bounded backward scan over at most `max_window` characters!
                if !before_caret.ends_with(close.as_str()) {
                    return (None, close.len() + 1);
                }
                let body_end = before_caret.len() - close.len();
                let prefix_slice = &before_caret[..body_end];
                let mut steps = close.len();
                let mut matched_chars = 0usize;
                let mut body_start = body_end;

                for (byte_idx, ch) in prefix_slice.char_indices().rev() {
                    steps += 1;
                    if steps > max_window {
                        return (None, steps);
                    }
                    // Check if `open` ends right after `byte_idx` or starts at `byte_idx`
                    if matched_chars >= *min_len
                        && prefix_slice[..body_start].ends_with(open.as_str())
                    {
                        break;
                    }
                    if !char_class.matches(ch) || matched_chars >= *max_len {
                        break;
                    }
                    matched_chars += 1;
                    body_start = byte_idx;
                }

                if matched_chars < *min_len || matched_chars > *max_len {
                    return (None, steps);
                }
                if !prefix_slice[..body_start].ends_with(open.as_str()) {
                    return (None, steps);
                }
                let match_start = body_start - open.len();
                let captured = before_caret[body_start..body_end].to_owned();
                (Some((match_start, before_caret.len(), captured)), steps)
            }
            Self::Linear(pat) => {
                let (m, steps) = pat.match_suffix(before_caret, max_window);
                match m {
                    Some(lm) => (
                        Some((
                            lm.start_byte,
                            lm.end_byte,
                            before_caret[lm.start_byte..lm.end_byte].to_owned(),
                        )),
                        steps,
                    ),
                    None => (None, steps),
                }
            }
        }
    }
}

/// Declarative action executed when an [`ExtInputRuleSpec`] matches (`§9.4`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum InputRuleAction {
    ConvertBlock {
        block_type: BlockTypeId,
        properties: PropertyMap,
    },
    ReplaceWithInlineAtom {
        kind: String,
        capture_attr: String,
        static_attrs: InlineAttrs,
    },
    ReplaceWithHighlight {
        color: String,
    },
}

/// Validated input rule contribution (`§9.4`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtInputRuleSpec {
    pub id: String,
    pub pattern: InputPattern,
    pub action: InputRuleAction,
}

impl ExtInputRuleSpec {
    pub fn validate(
        &self,
        ext_id: &str,
        first_party: bool,
        limits: &ExtensionLimits,
    ) -> Result<(), ExtDiag> {
        validate_namespaced_contribution_id(ext_id, &self.id, first_party)?;
        self.pattern
            .validate(ext_id, limits)
            .map_err(|d| d.with_contribution(&self.id))?;
        match &self.action {
            InputRuleAction::ConvertBlock { block_type, .. } => {
                if block_type.as_str().trim().is_empty() {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        "convert_block target cannot be empty",
                    )
                    .with_contribution(&self.id));
                }
            }
            InputRuleAction::ReplaceWithInlineAtom {
                kind, capture_attr, ..
            } => {
                if kind.trim().is_empty() || capture_attr.trim().is_empty() {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        "replace_with_inline_atom requires non-empty kind and capture_attr",
                    )
                    .with_contribution(&self.id));
                }
            }
            InputRuleAction::ReplaceWithHighlight { color } => {
                ravz_doc::richtext::validate_safe_color_token(color).map_err(|e| {
                    ExtDiag::error(codes::EXT_008, ext_id, e.to_string())
                        .with_contribution(&self.id)
                })?;
            }
        }
        Ok(())
    }

    /// Evaluates this input rule against `state`. Never fires during IME composition, read-only
    /// mode, non-collapsed selections, or inside `TextCapability::PlainText` (`core.code_block`).
    #[must_use]
    pub fn try_match_state(
        &self,
        state: &EditorState,
        max_window: usize,
    ) -> Option<TransactionPlan> {
        if state.is_read_only() || state.has_active_composition() {
            return None;
        }
        let Selection::Collapsed(pos) = state.selection else {
            return None;
        };
        let blk = state.doc.block(pos.block_id)?;
        let def = state.registry.get(&blk.block_type)?;
        // Never fire markdown/inline input rules inside plain-text code blocks or void blocks (`§9.4`)!
        if def.text_capability != TextCapability::RichText {
            return None;
        }
        let plain = blk.content.to_plain_text();
        if pos.offset > plain.len() || !plain.is_char_boundary(pos.offset) {
            return None;
        }
        let before_caret = &plain[..pos.offset];
        let (Some((start, end, captured)), _steps) =
            self.pattern.match_with_steps(before_caret, max_window)
        else {
            return None;
        };

        match &self.action {
            InputRuleAction::ConvertBlock {
                block_type,
                properties,
            } => {
                let target_def = state.registry.get(block_type)?;
                let mut merged = target_def.validator.default_properties();
                for (k, v) in properties {
                    merged.insert(k.clone(), v.clone());
                }
                let mut plan = TransactionPlan::new(vec![
                    Operation::DeleteText {
                        block_id: pos.block_id,
                        start,
                        end,
                    },
                    Operation::ChangeBlockType {
                        id: pos.block_id,
                        new_type: block_type.clone(),
                        new_properties: Some(merged),
                        child_policy: ChildConversionPolicy::LiftToParent,
                    },
                ])
                .with_selection(Selection::Collapsed(TextPosition::new(pos.block_id, start)));
                plan.force_new_history_group = true;
                Some(plan)
            }
            InputRuleAction::ReplaceWithInlineAtom {
                kind,
                capture_attr,
                static_attrs,
            } => {
                let mut attrs = static_attrs.clone();
                attrs.insert(capture_attr.clone(), InlineAttrValue::String(captured));
                let new_caret = start + ravz_doc::richtext::INLINE_NODE_UTF8_LEN;
                let mut plan = TransactionPlan::new(vec![
                    Operation::DeleteText {
                        block_id: pos.block_id,
                        start,
                        end,
                    },
                    Operation::InsertInlineNode {
                        block_id: pos.block_id,
                        offset: start,
                        segment: InlineSegment::InlineNode {
                            kind: kind.clone(),
                            attrs,
                            marks: MarkSet::new(),
                        },
                    },
                ])
                .with_selection(Selection::Collapsed(TextPosition::new(
                    pos.block_id,
                    new_caret,
                )));
                plan.force_new_history_group = true;
                Some(plan)
            }
            InputRuleAction::ReplaceWithHighlight { color } => {
                let mark = Mark::highlight(color.clone()).ok()?;
                let mut ms = MarkSet::new();
                ms.insert(mark).ok()?;
                let new_caret = start + captured.len();
                let mut plan = TransactionPlan::new(vec![
                    Operation::DeleteText {
                        block_id: pos.block_id,
                        start,
                        end,
                    },
                    Operation::InsertText {
                        block_id: pos.block_id,
                        offset: start,
                        text: captured,
                        marks: ms,
                    },
                ])
                .with_selection(Selection::Collapsed(TextPosition::new(
                    pos.block_id,
                    new_caret,
                )));
                plan.force_new_history_group = true;
                Some(plan)
            }
        }
    }
}

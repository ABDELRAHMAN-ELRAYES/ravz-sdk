//! Markdown-inspired live typing [`InputRuleSet`] with immediate Backspace-undo (`ADR-E09` / Section 14.3).
//!
//! Input rules inspect the text immediately preceding a collapsed caret after a single-character
//! insertion (outside `core.code` and outside active IME composition) and plan a separate atomic
//! conversion transaction so pressing `Backspace` immediately afterwards undoes ONLY the conversion
//! and restores the literal typed trigger characters.

use ravz_doc::kernel::{Operation, Selection, TextPosition, TransactionPlan};
use ravz_doc::richtext::Mark;
use ravz_doc::{
    builtin, BlockTypeId, ChildConversionPolicy, PropertyMap, PropertyValue, TextCapability,
};

use crate::state::EditorState;

/// Configurable set of block-prefix and inline-delimiter typing rules.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct InputRuleSet {
    pub enabled: bool,
}

impl Default for InputRuleSet {
    fn default() -> Self {
        Self { enabled: true }
    }
}

impl InputRuleSet {
    #[must_use]
    pub const fn new() -> Self {
        Self { enabled: true }
    }

    /// Evaluates whether the text ending at the current collapsed selection in `state` matches a
    /// block-prefix or inline-mark input rule, returning an atomic [`TransactionPlan`] (forced into
    /// its own history group so immediate `undo` / `Backspace` reverts just the conversion).
    #[must_use]
    pub fn match_after_text_insert(&self, state: &EditorState) -> Option<TransactionPlan> {
        if !self.enabled || state.is_read_only() || state.has_active_composition() {
            return None;
        }
        let Selection::Collapsed(pos) = state.selection else {
            return None;
        };
        let block = state.doc.block(pos.block_id)?;
        if block.block_type.as_str() == builtin::CODE {
            return None;
        }
        let def = state.registry.get(&block.block_type)?;
        if def.text_capability != TextCapability::RichText {
            return None;
        }

        let plain = block.content.to_plain_text();
        let prefix = plain.get(..pos.offset)?;

        // 1. Block-prefix rules (only on `core.paragraph` when prefix equals the entire leading trigger).
        if block.block_type.as_str() == builtin::PARAGRAPH {
            if let Some((new_type, props, trigger_len)) = match_block_prefix(prefix) {
                let ops = vec![
                    Operation::DeleteText {
                        block_id: pos.block_id,
                        start: 0,
                        end: trigger_len,
                    },
                    Operation::ChangeBlockType {
                        id: pos.block_id,
                        new_type,
                        new_properties: Some(props),
                        child_policy: ChildConversionPolicy::LiftToParent,
                    },
                ];
                return Some(
                    TransactionPlan::new(ops)
                        .with_selection(Selection::Collapsed(TextPosition::new(pos.block_id, 0)))
                        .force_new_group(),
                );
            }
        }

        // 2. Inline mark rules (`**bold**`, `*italic*`, `` `code` ``, `~~strike~~`).
        match_inline_rule(pos.block_id, pos.offset, prefix)
    }
}

fn match_block_prefix(prefix: &str) -> Option<(BlockTypeId, PropertyMap, usize)> {
    for (pat, level) in [("### ", 3_i64), ("## ", 2_i64), ("# ", 1_i64)] {
        if prefix == pat {
            let mut props = PropertyMap::new();
            props.insert("level".to_owned(), PropertyValue::Int(level));
            return Some((BlockTypeId::from_static(builtin::HEADING), props, pat.len()));
        }
    }
    if prefix == "- " || prefix == "* " {
        return Some((
            BlockTypeId::from_static(builtin::BULLET_LIST_ITEM),
            PropertyMap::new(),
            prefix.len(),
        ));
    }
    if prefix == "1. " {
        return Some((
            BlockTypeId::from_static(builtin::NUMBERED_LIST_ITEM),
            PropertyMap::new(),
            prefix.len(),
        ));
    }
    if prefix == "[] " || prefix == "[ ] " {
        let mut props = PropertyMap::new();
        props.insert("checked".to_owned(), PropertyValue::Bool(false));
        return Some((
            BlockTypeId::from_static(builtin::TODO_ITEM),
            props,
            prefix.len(),
        ));
    }
    if prefix == "[x] " {
        let mut props = PropertyMap::new();
        props.insert("checked".to_owned(), PropertyValue::Bool(true));
        return Some((
            BlockTypeId::from_static(builtin::TODO_ITEM),
            props,
            prefix.len(),
        ));
    }
    if prefix == "> " {
        return Some((
            BlockTypeId::from_static(builtin::QUOTE),
            PropertyMap::new(),
            prefix.len(),
        ));
    }
    if prefix == "``` " || prefix == "```" {
        let mut props = PropertyMap::new();
        props.insert(
            "language".to_owned(),
            PropertyValue::String("plain".to_owned()),
        );
        return Some((BlockTypeId::from_static(builtin::CODE), props, prefix.len()));
    }
    None
}

fn match_inline_rule(
    block_id: ravz_doc::BlockId,
    end_offset: usize,
    prefix: &str,
) -> Option<TransactionPlan> {
    let patterns: [(&str, Mark); 4] = [
        ("**", Mark::Bold),
        ("~~", Mark::Strikethrough),
        ("`", Mark::InlineCode),
        ("*", Mark::Italic),
    ];

    for (delim, mark) in patterns {
        if !prefix.ends_with(delim) {
            continue;
        }
        // Avoid treating `**` as single `*` italic closing delimiter.
        if delim == "*" && prefix.ends_with("**") {
            continue;
        }
        let body_end = end_offset - delim.len();
        let before_closing = &prefix[..body_end];
        let Some(open_pos) = before_closing.rfind(delim) else {
            continue;
        };
        if delim == "*" && open_pos > 0 && before_closing.as_bytes()[open_pos - 1] == b'*' {
            continue;
        }
        let inner_start = open_pos + delim.len();
        let inner = &before_closing[inner_start..];
        if inner.is_empty()
            || inner.starts_with(char::is_whitespace)
            || inner.ends_with(char::is_whitespace)
        {
            continue;
        }
        let new_inner_end = open_pos + inner.len();
        let ops = vec![
            // Delete closing delimiter first (higher offset) so earlier offsets stay valid.
            Operation::DeleteText {
                block_id,
                start: body_end,
                end: end_offset,
            },
            // Delete opening delimiter.
            Operation::DeleteText {
                block_id,
                start: open_pos,
                end: inner_start,
            },
            // Apply mark to the surviving inner text `[open_pos..new_inner_end]`.
            Operation::ApplyMark {
                block_id,
                start: open_pos,
                end: new_inner_end,
                mark,
            },
        ];
        return Some(
            TransactionPlan::new(ops)
                .with_selection(Selection::Collapsed(TextPosition::new(
                    block_id,
                    new_inner_end,
                )))
                .force_new_group(),
        );
    }
    None
}

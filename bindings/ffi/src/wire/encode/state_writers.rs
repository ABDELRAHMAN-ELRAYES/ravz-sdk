use crate::ravz_doc::{Document, SeededIdGenerator};
use crate::ravz_editor::{
    resolve_selection_marks, EditorEngine, EditorMode, Selection, SelectionDirection,
};

use crate::error::push_json_escaped;
use crate::handle::FfiClock;

use super::primitives::{write_block_id_array, write_marks};

pub(super) fn write_selection_snapshot(out: &mut String, sel: &Selection, doc: &Document) {
    match sel {
        Selection::None => out.push_str("{\"kind\":\"none\"}"),
        Selection::Collapsed(pos) => {
            let u16_off = doc
                .block(pos.block_id)
                .and_then(|b| b.content.utf8_to_utf16(pos.offset).ok())
                .unwrap_or(0);
            out.push_str("{\"kind\":\"collapsed\",\"blockId\":");
            push_json_escaped(out, &pos.block_id.to_wire_string());
            out.push_str(",\"offsetUtf8\":");
            out.push_str(&pos.offset.to_string());
            out.push_str(",\"offsetUtf16\":");
            out.push_str(&u16_off.to_string());
            out.push('}');
        }
        Selection::TextRange {
            anchor,
            focus,
            direction,
        } => {
            let a_u16 = doc
                .block(anchor.block_id)
                .and_then(|b| b.content.utf8_to_utf16(anchor.offset).ok())
                .unwrap_or(0);
            let f_u16 = doc
                .block(focus.block_id)
                .and_then(|b| b.content.utf8_to_utf16(focus.offset).ok())
                .unwrap_or(0);
            out.push_str("{\"kind\":\"textRange\",\"anchor\":{\"blockId\":");
            push_json_escaped(out, &anchor.block_id.to_wire_string());
            out.push_str(",\"offsetUtf8\":");
            out.push_str(&anchor.offset.to_string());
            out.push_str(",\"offsetUtf16\":");
            out.push_str(&a_u16.to_string());
            out.push_str("},\"focus\":{\"blockId\":");
            push_json_escaped(out, &focus.block_id.to_wire_string());
            out.push_str(",\"offsetUtf8\":");
            out.push_str(&focus.offset.to_string());
            out.push_str(",\"offsetUtf16\":");
            out.push_str(&f_u16.to_string());
            out.push_str("},\"direction\":");
            push_json_escaped(
                out,
                match direction {
                    SelectionDirection::Forward => "forward",
                    SelectionDirection::Backward => "backward",
                },
            );
            out.push('}');
        }
        Selection::Block(ids) => {
            out.push_str("{\"kind\":\"block\",\"blockIds\":");
            write_block_id_array(out, ids);
            out.push('}');
        }
    }
}

pub(super) fn write_toolbar_snapshot(
    out: &mut String,
    engine: &EditorEngine<SeededIdGenerator, FfiClock>,
) {
    let st = engine.state();
    let (active_marks, partial_marks) =
        resolve_selection_marks(&st.selection, &st.stored_marks, &st.doc, &st.registry);
    out.push_str("{\"activeMarks\":");
    write_marks(out, &active_marks);
    out.push_str(",\"partialMarks\":");
    write_marks(out, &partial_marks);
    out.push_str(",\"canUndo\":");
    out.push_str(if st.history.can_undo() {
        "true"
    } else {
        "false"
    });
    out.push_str(",\"canRedo\":");
    out.push_str(if st.history.can_redo() {
        "true"
    } else {
        "false"
    });
    out.push_str(",\"undoLen\":");
    out.push_str(&st.history.undo_len().to_string());
    out.push_str(",\"redoLen\":");
    out.push_str(&st.history.redo_len().to_string());
    out.push_str(",\"mode\":");
    push_json_escaped(
        out,
        match st.mode {
            EditorMode::Editable => "editable",
            EditorMode::ReadOnly => "readOnly",
        },
    );
    out.push('}');
}

pub(super) fn write_convertible_targets(
    out: &mut String,
    registry: &crate::ravz_doc::BlockRegistry,
) {
    out.push('{');
    for (idx, (tid, def)) in registry.definitions().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_json_escaped(out, tid.as_str());
        out.push_str(":[");
        for (c_idx, target) in def.convertible_to.iter().enumerate() {
            if c_idx > 0 {
                out.push(',');
            }
            push_json_escaped(out, target.as_str());
        }
        out.push(']');
    }
    out.push('}');
}

pub(super) fn write_composition_snapshot(
    out: &mut String,
    engine: &EditorEngine<SeededIdGenerator, FfiClock>,
) {
    let Some(comp) = engine.state().composition.as_ref().filter(|c| c.active) else {
        out.push_str("null");
        return;
    };
    let start_u16 = engine
        .document()
        .block(comp.block_id)
        .and_then(|b| b.content.utf8_to_utf16(comp.range_start).ok())
        .unwrap_or(0);
    out.push_str("{\"blockId\":");
    push_json_escaped(out, &comp.block_id.to_wire_string());
    out.push_str(",\"rangeStartUtf8\":");
    out.push_str(&comp.range_start.to_string());
    out.push_str(",\"rangeStartUtf16\":");
    out.push_str(&start_u16.to_string());
    out.push_str(",\"composingText\":");
    push_json_escaped(out, &comp.composing_text);
    out.push_str(",\"selectionUtf16\":");
    out.push_str(&comp.selection_utf16.to_string());
    out.push_str(",\"active\":true}");
}

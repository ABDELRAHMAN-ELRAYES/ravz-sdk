use crate::ravz_doc::richtext::InlineSegment;
use crate::ravz_doc::Block;
use crate::ravz_editor::{DocumentSlice, SliceNode};

use crate::error::push_json_escaped;

use super::primitives::{
    write_inline_attrs, write_marks, write_parent_key, write_props, write_rt_segments_for_wire,
};

#[must_use]
pub fn encode_slice(slice: &DocumentSlice) -> Vec<u8> {
    let mut out = String::with_capacity(128 + slice.nodes.len() * 96);
    out.push_str("{\"nodes\":[");
    for (idx, node) in slice.nodes.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        write_slice_node(&mut out, node);
    }
    out.push_str("]}");
    out.into_bytes()
}

pub(super) fn write_slice_node(out: &mut String, node: &SliceNode) {
    out.push_str("{\"blockType\":");
    push_json_escaped(out, node.block_type.as_str());
    out.push_str(",\"properties\":");
    write_props(out, &node.properties);
    out.push_str(",\"content\":");
    write_rt_segments_for_wire(out, &node.content);
    out.push_str(",\"children\":[");
    for (idx, child) in node.children.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        write_slice_node(out, child);
    }
    out.push_str("]}");
}

pub(super) fn write_block_snapshot(out: &mut String, block: &Block) {
    let plain = block.content.to_plain_text();
    let utf8_len = block.content.len_utf8();
    let utf16_len = block.content.len_utf16();

    out.push('{');
    out.push_str("\"id\":");
    push_json_escaped(out, &block.id.to_wire_string());
    out.push_str(",\"blockType\":");
    push_json_escaped(out, block.block_type.as_str());
    out.push_str(",\"parentId\":");
    write_parent_key(out, block.parent_id);
    out.push_str(",\"position\":");
    push_json_escaped(out, block.position.as_str());
    out.push_str(",\"plainText\":");
    push_json_escaped(out, &plain);
    out.push_str(",\"utf8Len\":");
    out.push_str(&utf8_len.to_string());
    out.push_str(",\"utf16Len\":");
    out.push_str(&utf16_len.to_string());
    out.push_str(",\"properties\":");
    write_props(out, &block.properties);
    out.push_str(",\"runs\":[");

    let mut cur_u8 = 0usize;
    let mut cur_u16 = 0usize;
    for (idx, seg) in block.content.segments().iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        let seg_u8 = seg.len_utf8();
        let seg_u16 = seg.len_utf16();
        out.push('{');
        match seg {
            InlineSegment::Text { text, marks } => {
                out.push_str("\"kind\":\"text\",\"text\":");
                push_json_escaped(out, text);
                out.push_str(",\"marks\":");
                write_marks(out, marks);
            }
            InlineSegment::HardBreak => {
                out.push_str("\"kind\":\"hard_break\",\"text\":\"\\n\",\"marks\":[]");
            }
            InlineSegment::InlineNode { kind, attrs, marks } => {
                out.push_str("\"kind\":\"inline_node\",\"nodeType\":");
                push_json_escaped(out, kind);
                out.push_str(",\"text\":\"\\ufffc\",\"attrs\":");
                write_inline_attrs(out, attrs);
                out.push_str(",\"marks\":");
                write_marks(out, marks);
            }
        }
        out.push_str(",\"startUtf8\":");
        out.push_str(&cur_u8.to_string());
        out.push_str(",\"endUtf8\":");
        out.push_str(&(cur_u8 + seg_u8).to_string());
        out.push_str(",\"startUtf16\":");
        out.push_str(&cur_u16.to_string());
        out.push_str(",\"endUtf16\":");
        out.push_str(&(cur_u16 + seg_u16).to_string());
        out.push('}');
        cur_u8 += seg_u8;
        cur_u16 += seg_u16;
    }
    out.push_str("]}");
}

use crate::ravz_doc::richtext::{
    InlineAttrValue, InlineAttrs, InlineSegment, Mark, MarkSet, RichText,
};
use crate::ravz_doc::{BlockId, ParentId, PropertyMap, PropertyValue};

use crate::error::push_json_escaped;

pub(super) fn write_rt_segments_for_wire(out: &mut String, rt: &RichText) {
    out.push('[');
    for (idx, seg) in rt.segments().iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        match seg {
            InlineSegment::Text { text, marks } => {
                out.push_str("{\"kind\":\"text\",\"text\":");
                push_json_escaped(out, text);
                out.push_str(",\"marks\":");
                write_marks(out, marks);
                out.push('}');
            }
            InlineSegment::HardBreak => out.push_str("{\"kind\":\"hard_break\"}"),
            InlineSegment::InlineNode { kind, attrs, marks } => {
                out.push_str("{\"kind\":\"inline_node\",\"nodeType\":");
                push_json_escaped(out, kind);
                out.push_str(",\"attrs\":");
                write_inline_attrs(out, attrs);
                out.push_str(",\"marks\":");
                write_marks(out, marks);
                out.push('}');
            }
        }
    }
    out.push(']');
}

pub(super) fn write_marks(out: &mut String, marks: &MarkSet) {
    out.push('[');
    for (idx, m) in marks.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        match m {
            Mark::Bold => out.push_str("{\"type\":\"bold\"}"),
            Mark::Italic => out.push_str("{\"type\":\"italic\"}"),
            Mark::Underline => out.push_str("{\"type\":\"underline\"}"),
            Mark::Strikethrough => out.push_str("{\"type\":\"strikethrough\"}"),
            Mark::InlineCode => out.push_str("{\"type\":\"code\"}"),
            Mark::Link { href, title } => {
                out.push_str("{\"type\":\"link\",\"href\":");
                push_json_escaped(out, href);
                out.push_str(",\"title\":");
                match title {
                    Some(t) => push_json_escaped(out, t),
                    None => out.push_str("null"),
                }
                out.push('}');
            }
            Mark::TextColor { color } => {
                out.push_str("{\"type\":\"textColor\",\"color\":");
                push_json_escaped(out, color);
                out.push('}');
            }
            Mark::Highlight { color } => {
                out.push_str("{\"type\":\"highlight\",\"color\":");
                push_json_escaped(out, color);
                out.push('}');
            }
        }
    }
    out.push(']');
}

pub(super) fn write_props(out: &mut String, props: &PropertyMap) {
    out.push('{');
    for (idx, (k, v)) in props.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_json_escaped(out, k);
        out.push(':');
        write_prop_value(out, v);
    }
    out.push('}');
}

pub(super) fn write_prop_value(out: &mut String, val: &PropertyValue) {
    match val {
        PropertyValue::Null => out.push_str("null"),
        PropertyValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        PropertyValue::Int(n) => out.push_str(&n.to_string()),
        PropertyValue::Float(f) => out.push_str(&f.to_string()),
        PropertyValue::String(s) => push_json_escaped(out, s),
        PropertyValue::List(items) => {
            out.push('[');
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_prop_value(out, item);
            }
            out.push(']');
        }
        PropertyValue::Map(m) => write_props(out, m),
    }
}

pub(super) fn write_inline_attrs(out: &mut String, attrs: &InlineAttrs) {
    out.push('{');
    for (a_idx, (k, v)) in attrs.iter().enumerate() {
        if a_idx > 0 {
            out.push(',');
        }
        push_json_escaped(out, k);
        out.push(':');
        match v {
            InlineAttrValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            InlineAttrValue::Int(n) => out.push_str(&n.to_string()),
            InlineAttrValue::Float(f) => out.push_str(&f.to_string()),
            InlineAttrValue::String(s) => push_json_escaped(out, s),
        }
    }
    out.push('}');
}

pub(super) fn write_block_id_array(out: &mut String, ids: &[BlockId]) {
    out.push('[');
    for (idx, id) in ids.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_json_escaped(out, &id.to_wire_string());
    }
    out.push(']');
}

pub(super) fn write_parent_id_array(out: &mut String, parents: &[ParentId]) {
    out.push('[');
    for (idx, p) in parents.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        write_parent_key(out, *p);
    }
    out.push(']');
}

pub(super) fn write_parent_key(out: &mut String, parent: ParentId) {
    match parent {
        ParentId::Root => out.push_str("\"root\""),
        ParentId::Block(id) => push_json_escaped(out, &id.to_wire_string()),
    }
}

mod pillar1_suites;
mod pillar2_suites;

use std::fs;
use std::path::{Path, PathBuf};

use ravz_doc::{
    parse_json_bounded, BlockId, CodecLimits, JsonValue, ParentId, PropertyMap, PropertyValue,
};

use pillar1_suites::{
    run_document_ops_vector_file, run_ordering_vector_file, run_rich_text_vector_file,
    run_serialization_vector_file,
};
use pillar2_suites::{
    run_editor_tx_vector_file, run_extensions_vector_file, run_ime_composition_vector_file,
};

/// Summary of executed conformance vectors across Pillar 1, Pillar 2, and Phase 3 Render suites.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct ConformanceReport {
    pub skeleton_vectors: usize,
    pub rich_text_vectors: usize,
    pub ordering_vectors: usize,
    pub operation_vectors: usize,
    pub serialization_vectors: usize,
    pub editor_transaction_vectors: usize,
    pub ime_composition_vectors: usize,
    pub extension_vectors: usize,
    pub render_vectors: usize,
    pub api_vectors: usize,
    pub ext_vectors: usize,
}

impl ConformanceReport {
    #[must_use]
    pub const fn total(&self) -> usize {
        self.skeleton_vectors
            + self.rich_text_vectors
            + self.ordering_vectors
            + self.operation_vectors
            + self.serialization_vectors
            + self.editor_transaction_vectors
            + self.ime_composition_vectors
            + self.extension_vectors
            + self.render_vectors
            + self.api_vectors
            + self.ext_vectors
    }
}

/// Runs all Pillar 1, Pillar 2, and Phase 3 Render JSON conformance vector files under `vectors_root`.
pub fn run_all_conformance_suites(vectors_root: &Path) -> ConformanceReport {
    let mut report = ConformanceReport::default();

    for file in sorted_json_files(&vectors_root.join("doc/richtext-unicode")) {
        report.rich_text_vectors += run_rich_text_vector_file(&file);
    }
    for file in sorted_json_files(&vectors_root.join("doc/ordering")) {
        report.ordering_vectors += run_ordering_vector_file(&file);
    }
    for file in sorted_json_files(&vectors_root.join("doc/operations")) {
        report.operation_vectors += run_document_ops_vector_file(&file);
    }
    for file in sorted_json_files(&vectors_root.join("doc/serialization")) {
        report.serialization_vectors += run_serialization_vector_file(&file);
    }
    for file in sorted_json_files(&vectors_root.join("editor/transactions")) {
        report.editor_transaction_vectors += run_editor_tx_vector_file(&file);
    }
    for file in sorted_json_files(&vectors_root.join("editor/ime-composition")) {
        report.ime_composition_vectors += run_ime_composition_vector_file(&file);
    }
    let ext_dir = vectors_root.join("editor/extensions");
    if ext_dir.exists() {
        for file in sorted_json_files(&ext_dir) {
            report.extension_vectors += run_extensions_vector_file(&file);
        }
    }

    #[cfg(feature = "render-target")]
    {
        let render_dir = vectors_root.join("render");
        if render_dir.exists() {
            for file in walk_sorted_json_files(&render_dir) {
                report.render_vectors += crate::targets::render::run_render_vector_file(&file);
            }
        }
    }

    #[cfg(feature = "api-target")]
    {
        let skel_dir = vectors_root.join("skeleton");
        if skel_dir.exists() {
            for file in walk_sorted_json_files(&skel_dir) {
                report.skeleton_vectors += crate::targets::api::run_skeleton_vector_file(&file);
            }
        }
        let api_dir = vectors_root.join("api");
        if api_dir.exists() {
            for file in walk_sorted_json_files(&api_dir) {
                report.api_vectors += crate::targets::api::run_api_vector_file(&file);
            }
        }
    }

    #[cfg(feature = "ext-target")]
    {
        let ext_v_dir = vectors_root.join("extension");
        if ext_v_dir.exists() {
            for file in walk_sorted_json_files(&ext_v_dir) {
                report.ext_vectors += crate::targets::ext::run_ext_vector_file(&file);
            }
        }
    }

    report
}

fn sorted_json_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let entries = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("failed to read vector directory {}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("json") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[cfg(feature = "render-target")]
fn walk_sorted_json_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let entries = fs::read_dir(&cur)
            .unwrap_or_else(|e| panic!("failed to read vector directory {}: {e}", cur.display()));
        for entry in entries {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|s| s.to_str()) == Some("json") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

pub(crate) fn load_json(path: &Path) -> JsonValue {
    let raw = fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("failed reading {}: {e}", path.display()));
    parse_json_bounded(&raw, &CodecLimits::default())
        .unwrap_or_else(|e| panic!("invalid JSON in {}: {e}", path.display()))
}

pub(crate) fn parse_parent_field(val: Option<&JsonValue>) -> ParentId {
    match val {
        None | Some(JsonValue::Null) => ParentId::Root,
        Some(v) => ParentId::Block(parse_req_block_id(Some(v))),
    }
}

pub(crate) fn parse_opt_block_id(val: Option<&JsonValue>) -> Option<BlockId> {
    match val {
        None | Some(JsonValue::Null) => None,
        Some(v) => Some(parse_req_block_id(Some(v))),
    }
}

pub(crate) fn parse_req_block_id(val: Option<&JsonValue>) -> BlockId {
    match val.expect("missing blockId") {
        JsonValue::Int(n) => BlockId::new(*n as u128).unwrap(),
        JsonValue::String(s) => BlockId::from_wire_str(s).unwrap(),
        other => panic!("unexpected blockId value {other:?}"),
    }
}

pub(crate) fn json_to_prop_map(val: &JsonValue) -> PropertyMap {
    let obj = val.as_object().expect("property map object");
    let mut map = PropertyMap::new();
    for (k, v) in obj {
        map.insert(k.clone(), json_to_prop_val(v));
    }
    map
}

pub(crate) fn json_to_prop_val(val: &JsonValue) -> PropertyValue {
    match val {
        JsonValue::Null => PropertyValue::Null,
        JsonValue::Bool(b) => PropertyValue::Bool(*b),
        JsonValue::Int(n) => PropertyValue::Int(*n),
        JsonValue::Float(f) => PropertyValue::Float(*f),
        JsonValue::String(s) => PropertyValue::String(s.clone()),
        JsonValue::Array(arr) => PropertyValue::List(arr.iter().map(json_to_prop_val).collect()),
        JsonValue::Object(obj) => {
            let mut m = PropertyMap::new();
            for (k, v) in obj {
                m.insert(k.clone(), json_to_prop_val(v));
            }
            PropertyValue::Map(m)
        }
    }
}

//! Derived table structure, cell positions, header flags, and malformed fallback (`§7.3`).

use ravz_doc::{
    codes, Block, BlockId, Diagnostic, DiagnosticSeverity, Document, ParentId, PropertyValue,
};

use crate::views::{TableSemanticsKind, ViewRegistry};

/// Derived 0-based coordinates and 1-based counts/spans for a table row or cell (`§7.3`, `§11.2`).
///
/// `row_span` and `col_span` are fixed at `1` in v1 and included so spanned cells are additive later.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TablePos {
    pub row_index: u32,
    pub col_index: u32,
    pub row_count: u32,
    pub col_count: u32,
    pub row_span: u32,
    pub col_span: u32,
    pub is_header_row: bool,
    pub is_header_col: bool,
}

/// Derived cell inside a property-matrix table (`core.table`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DerivedTableCell {
    pub slot_index: u32,
    pub text: String,
    pub pos: TablePos,
}

/// Derived row inside a property-matrix table (`core.table`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DerivedTableRow {
    pub row_index: u32,
    pub is_header_row: bool,
    pub cells: Vec<DerivedTableCell>,
}

/// Derived rectangular grid (or deterministic degraded fallback) for `TableSemanticsKind::PropertyMatrix`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DerivedTableGrid {
    pub row_count: u32,
    pub col_count: u32,
    pub has_header_row: bool,
    pub degraded_fallback: bool,
    pub rows: Vec<DerivedTableRow>,
    pub column_widths: Vec<u32>,
    pub column_alignments: Vec<String>,
    pub column_valignments: Vec<String>,
    pub column_colors: Vec<String>,
    pub row_colors: Vec<String>,
}

/// Derives [`DerivedTableGrid`] from a `PropertyMatrix` block (`core.table`).
///
/// If an unvalidated or recovered block violates rectangularity (missing `rows`, ragged row lengths,
/// or non-string cells), emits a `REN-013` warning diagnostic and degrades deterministically to a
/// 1-column plain cell sequence without panicking (`§7.3`).
#[must_use]
pub fn derive_property_matrix_table(block: &Block) -> (DerivedTableGrid, Option<Diagnostic>) {
    let has_header_row = match block.properties.get("has_header_row") {
        Some(PropertyValue::Bool(b)) => *b,
        _ => false,
    };
    let declared_cols = match block.properties.get("columns") {
        Some(PropertyValue::Int(n)) if *n >= 1 => u32::try_from(*n).ok(),
        _ => None,
    };

    if let (Some(cols), Some(PropertyValue::List(raw_rows))) =
        (declared_cols, block.properties.get("rows"))
    {
        if !raw_rows.is_empty() {
            let mut valid = true;
            let mut parsed_rows = Vec::with_capacity(raw_rows.len());
            let row_count = u32::try_from(raw_rows.len()).unwrap_or(u32::MAX);

            for (r_idx, row_val) in raw_rows.iter().enumerate() {
                let PropertyValue::List(raw_cells) = row_val else {
                    valid = false;
                    break;
                };
                if u32::try_from(raw_cells.len()).ok() != Some(cols) {
                    valid = false;
                    break;
                }
                let r_u32 = u32::try_from(r_idx).unwrap_or(u32::MAX);
                let is_hdr = has_header_row && r_u32 == 0;
                let mut cells = Vec::with_capacity(raw_cells.len());
                for (c_idx, cell_val) in raw_cells.iter().enumerate() {
                    let PropertyValue::String(s) = cell_val else {
                        valid = false;
                        break;
                    };
                    let c_u32 = u32::try_from(c_idx).unwrap_or(u32::MAX);
                    let slot_index = r_u32.saturating_mul(cols).saturating_add(c_u32);
                    cells.push(DerivedTableCell {
                        slot_index,
                        text: s.clone(),
                        pos: TablePos {
                            row_index: r_u32,
                            col_index: c_u32,
                            row_count,
                            col_count: cols,
                            row_span: 1,
                            col_span: 1,
                            is_header_row: is_hdr,
                            is_header_col: false,
                        },
                    });
                }
                if !valid {
                    break;
                }
                parsed_rows.push(DerivedTableRow {
                    row_index: r_u32,
                    is_header_row: is_hdr,
                    cells,
                });
            }

            if valid {
                let col_usize = usize::try_from(cols).unwrap_or(0);
                let row_usize = parsed_rows.len();
                let column_widths = match block.properties.get("column_widths") {
                    Some(PropertyValue::List(list)) if list.len() == col_usize => list
                        .iter()
                        .filter_map(|v| match v {
                            PropertyValue::Int(n) => u32::try_from(*n).ok(),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                let extract_str_list = |key: &str, expected: usize| -> Vec<String> {
                    match block.properties.get(key) {
                        Some(PropertyValue::List(list)) if list.len() == expected => list
                            .iter()
                            .filter_map(|v| match v {
                                PropertyValue::String(s) => Some(s.clone()),
                                _ => None,
                            })
                            .collect(),
                        _ => Vec::new(),
                    }
                };
                return (
                    DerivedTableGrid {
                        row_count,
                        col_count: cols,
                        has_header_row,
                        degraded_fallback: false,
                        rows: parsed_rows,
                        column_widths,
                        column_alignments: extract_str_list("column_alignments", col_usize),
                        column_valignments: extract_str_list("column_valignments", col_usize),
                        column_colors: extract_str_list("column_colors", col_usize),
                        row_colors: extract_str_list("row_colors", row_usize),
                    },
                    None,
                );
            }
        }
    }

    // Malformed fallback: flatten any string cells found into a deterministic 1-column sequence.
    let mut flat_strings = Vec::new();
    if let Some(PropertyValue::List(raw_rows)) = block.properties.get("rows") {
        for row_val in raw_rows {
            match row_val {
                PropertyValue::List(cells) => {
                    for cell in cells {
                        if let PropertyValue::String(s) = cell {
                            flat_strings.push(s.clone());
                        }
                    }
                }
                PropertyValue::String(s) => flat_strings.push(s.clone()),
                _ => {}
            }
        }
    }
    if flat_strings.is_empty() {
        flat_strings.push(String::new());
    }
    let row_count = u32::try_from(flat_strings.len()).unwrap_or(u32::MAX);
    let rows = flat_strings
        .into_iter()
        .enumerate()
        .map(|(idx, text)| {
            let r_u32 = u32::try_from(idx).unwrap_or(u32::MAX);
            DerivedTableRow {
                row_index: r_u32,
                is_header_row: false,
                cells: vec![DerivedTableCell {
                    slot_index: r_u32,
                    text,
                    pos: TablePos {
                        row_index: r_u32,
                        col_index: 0,
                        row_count,
                        col_count: 1,
                        row_span: 1,
                        col_span: 1,
                        is_header_row: false,
                        is_header_col: false,
                    },
                }],
            }
        })
        .collect();

    let diag = Diagnostic {
        code: codes::REN_013.as_str(),
        severity: DiagnosticSeverity::Warning,
        block_id: Some(block.id),
        detail: "malformed table properties degraded to 1-column fallback sequence".to_owned(),
    };
    (
        DerivedTableGrid {
            row_count,
            col_count: 1,
            has_header_row: false,
            degraded_fallback: true,
            rows,
            column_widths: Vec::new(),
            column_alignments: Vec::new(),
            column_valignments: Vec::new(),
            column_colors: Vec::new(),
            row_colors: Vec::new(),
        },
        Some(diag),
    )
}

/// Derives [`TablePos`] for container-based custom `ContainerRow` and `ContainerCell` blocks (`§7.3`).
#[must_use]
pub fn derive_container_table_pos(
    doc: &Document,
    views: &ViewRegistry,
    block_id: BlockId,
) -> (Option<TablePos>, Option<Diagnostic>) {
    let Some(block) = doc.block(block_id) else {
        return (None, None);
    };
    let Some(spec) = views.get(&block.block_type) else {
        return (None, None);
    };
    match spec.table_semantics {
        Some(TableSemanticsKind::ContainerRow) => {
            let ParentId::Block(table_id) = block.parent_id else {
                return (
                    None,
                    Some(Diagnostic {
                        code: codes::REN_013.as_str(),
                        severity: DiagnosticSeverity::Warning,
                        block_id: Some(block_id),
                        detail: "table row block is not inside a parent table block".to_owned(),
                    }),
                );
            };
            let rows = doc.children_of(ParentId::Block(table_id));
            let row_idx = rows.iter().position(|&id| id == block_id).unwrap_or(0);
            let cells = doc.children_of(ParentId::Block(block_id));
            let has_hdr = doc
                .block(table_id)
                .and_then(|tb| tb.properties.get("has_header_row"))
                .and_then(|v| match v {
                    PropertyValue::Bool(b) => Some(*b),
                    _ => None,
                })
                .unwrap_or(false);
            let r_u32 = u32::try_from(row_idx).unwrap_or(u32::MAX);
            (
                Some(TablePos {
                    row_index: r_u32,
                    col_index: 0,
                    row_count: u32::try_from(rows.len()).unwrap_or(u32::MAX),
                    col_count: u32::try_from(cells.len()).unwrap_or(u32::MAX),
                    row_span: 1,
                    col_span: 1,
                    is_header_row: has_hdr && r_u32 == 0,
                    is_header_col: false,
                }),
                None,
            )
        }
        Some(TableSemanticsKind::ContainerCell) => {
            let ParentId::Block(row_id) = block.parent_id else {
                return (
                    None,
                    Some(Diagnostic {
                        code: codes::REN_013.as_str(),
                        severity: DiagnosticSeverity::Warning,
                        block_id: Some(block_id),
                        detail: "table cell block is not inside a parent row block".to_owned(),
                    }),
                );
            };
            let Some(row_block) = doc.block(row_id) else {
                return (None, None);
            };
            let ParentId::Block(table_id) = row_block.parent_id else {
                return (
                    None,
                    Some(Diagnostic {
                        code: codes::REN_013.as_str(),
                        severity: DiagnosticSeverity::Warning,
                        block_id: Some(block_id),
                        detail: "table row parent is not inside a table block".to_owned(),
                    }),
                );
            };
            let rows = doc.children_of(ParentId::Block(table_id));
            let row_idx = rows.iter().position(|&id| id == row_id).unwrap_or(0);
            let cells = doc.children_of(ParentId::Block(row_id));
            let col_idx = cells.iter().position(|&id| id == block_id).unwrap_or(0);
            let has_hdr = doc
                .block(table_id)
                .and_then(|tb| tb.properties.get("has_header_row"))
                .and_then(|v| match v {
                    PropertyValue::Bool(b) => Some(*b),
                    _ => None,
                })
                .unwrap_or(false);
            let r_u32 = u32::try_from(row_idx).unwrap_or(u32::MAX);
            let c_u32 = u32::try_from(col_idx).unwrap_or(u32::MAX);
            (
                Some(TablePos {
                    row_index: r_u32,
                    col_index: c_u32,
                    row_count: u32::try_from(rows.len()).unwrap_or(u32::MAX),
                    col_count: u32::try_from(cells.len()).unwrap_or(u32::MAX),
                    row_span: 1,
                    col_span: 1,
                    is_header_row: has_hdr && r_u32 == 0,
                    is_header_col: false,
                }),
                None,
            )
        }
        _ => (None, None),
    }
}

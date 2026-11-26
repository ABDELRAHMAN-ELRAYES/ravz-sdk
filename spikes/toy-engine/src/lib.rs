#![forbid(unsafe_code)]
//! Shared Phase 0 toy model (`spikes/toy-engine`).
//! Pure `std` only. Throwaway spike code — never imported by production crates.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PositionUnit {
    Utf8,
    Utf16,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ToyBlock {
    pub id: String,
    pub text: String,
    pub bold: Vec<(usize, usize)>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ToyOp {
    InsertText {
        block_id: String,
        offset: usize,
        text: String,
    },
    DeleteRange {
        block_id: String,
        start: usize,
        end: usize,
    },
    SplitBlock {
        block_id: String,
        offset: usize,
        new_block_id: String,
    },
    SetBold {
        block_id: String,
        start: usize,
        end: usize,
    },
    RepeatInsert {
        block_id: String,
        offset: usize,
        chunk: String,
        repeat: usize,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ToyError {
    pub code: &'static str,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct ToyEngine {
    pub blocks: Vec<ToyBlock>,
    pub disposed: bool,
}

impl ToyEngine {
    #[must_use]
    pub fn new(blocks: Vec<ToyBlock>) -> Self {
        Self {
            blocks,
            disposed: false,
        }
    }

    pub fn dispose(&mut self) {
        self.disposed = true;
        self.blocks.clear();
    }

    pub fn apply_batch(
        &mut self,
        unit: PositionUnit,
        ops: &[ToyOp],
    ) -> Result<Vec<String>, ToyError> {
        if self.disposed {
            return Err(ToyError {
                code: "DISPOSED",
                message: "toy engine handle already disposed".to_owned(),
            });
        }
        let mut patched = Vec::new();
        let mut record_patch = |id: &str| {
            if !patched.iter().any(|p: &String| p == id) {
                patched.push(id.to_owned());
            }
        };

        for op in ops {
            match op {
                ToyOp::InsertText {
                    block_id,
                    offset,
                    text,
                } => {
                    let idx = self.find_block(block_id)?;
                    let byte_off = to_utf8_offset(&self.blocks[idx].text, *offset, unit)?;
                    self.blocks[idx].text.insert_str(byte_off, text);
                    record_patch(block_id);
                }
                ToyOp::RepeatInsert {
                    block_id,
                    offset,
                    chunk,
                    repeat,
                } => {
                    let idx = self.find_block(block_id)?;
                    let byte_off = to_utf8_offset(&self.blocks[idx].text, *offset, unit)?;
                    let payload = chunk.repeat(*repeat);
                    self.blocks[idx].text.insert_str(byte_off, &payload);
                    record_patch(block_id);
                }
                ToyOp::DeleteRange {
                    block_id,
                    start,
                    end,
                } => {
                    if start > end {
                        return Err(ToyError {
                            code: "INVALID_ARGUMENT",
                            message: "delete start > end".to_owned(),
                        });
                    }
                    let idx = self.find_block(block_id)?;
                    let s = to_utf8_offset(&self.blocks[idx].text, *start, unit)?;
                    let e = to_utf8_offset(&self.blocks[idx].text, *end, unit)?;
                    self.blocks[idx].text.replace_range(s..e, "");
                    record_patch(block_id);
                }
                ToyOp::SetBold {
                    block_id,
                    start,
                    end,
                } => {
                    if start >= end {
                        return Err(ToyError {
                            code: "INVALID_ARGUMENT",
                            message: "bold start >= end".to_owned(),
                        });
                    }
                    let idx = self.find_block(block_id)?;
                    let _ = to_utf8_offset(&self.blocks[idx].text, *start, unit)?;
                    let _ = to_utf8_offset(&self.blocks[idx].text, *end, unit)?;
                    self.blocks[idx].bold.push((*start, *end));
                    record_patch(block_id);
                }
                ToyOp::SplitBlock {
                    block_id,
                    offset,
                    new_block_id,
                } => {
                    let idx = self.find_block(block_id)?;
                    let byte_off = to_utf8_offset(&self.blocks[idx].text, *offset, unit)?;
                    let tail = self.blocks[idx].text.split_off(byte_off);
                    self.blocks.insert(
                        idx + 1,
                        ToyBlock {
                            id: new_block_id.clone(),
                            text: tail,
                            bold: Vec::new(),
                        },
                    );
                    record_patch(block_id);
                    record_patch(new_block_id);
                }
            }
        }
        Ok(patched)
    }

    fn find_block(&self, id: &str) -> Result<usize, ToyError> {
        self.blocks
            .iter()
            .position(|b| b.id == id)
            .ok_or_else(|| ToyError {
                code: "INVALID_ARGUMENT",
                message: format!("unknown block id {id}"),
            })
    }
}

pub fn to_utf8_offset(s: &str, offset: usize, unit: PositionUnit) -> Result<usize, ToyError> {
    match unit {
        PositionUnit::Utf8 => {
            if offset <= s.len() && s.is_char_boundary(offset) {
                Ok(offset)
            } else {
                Err(ToyError {
                    code: "INVALID_ARGUMENT",
                    message: format!("invalid UTF-8 boundary {offset}"),
                })
            }
        }
        PositionUnit::Utf16 => {
            let mut u16_acc = 0usize;
            for (byte_idx, ch) in s.char_indices() {
                if u16_acc == offset {
                    return Ok(byte_idx);
                }
                u16_acc += ch.len_utf16();
            }
            if u16_acc == offset {
                Ok(s.len())
            } else {
                Err(ToyError {
                    code: "INVALID_ARGUMENT",
                    message: format!("invalid UTF-16 offset {offset}"),
                })
            }
        }
    }
}

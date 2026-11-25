use ravz_doc::{BlockId, Document};

/// Independent linear sentinel-marker oracle for verifying `PositionMap` (`Bias::Before` / `Bias::After`).
///
/// Embeds a unique Private-Use-Area marker `'\u{E000}'` into a shadow string buffer at the tracked
/// `TextPosition`, replays text inserts, deletes, splits, and merges on the shadow buffer, and
/// reads back the marker's true post-edit `(BlockId, byte_offset)`.
#[derive(Clone, Debug)]
pub struct MarkerPositionOracle {
    pub blocks: Vec<(BlockId, String)>,
    marker: char,
}

impl MarkerPositionOracle {
    const SENTINEL: char = '\u{E000}';

    #[must_use]
    pub fn new(doc: &Document, tracked: ravz_doc::kernel::TextPosition) -> Self {
        let mut blocks = Vec::new();
        for id in doc.traverse_preorder() {
            if let Some(b) = doc.block(id) {
                let mut plain = b.content.to_plain_text();
                if id == tracked.block_id
                    && tracked.offset <= plain.len()
                    && plain.is_char_boundary(tracked.offset)
                {
                    plain.insert(tracked.offset, Self::SENTINEL);
                }
                blocks.push((id, plain));
            }
        }
        Self {
            blocks,
            marker: Self::SENTINEL,
        }
    }

    pub fn apply_insert(
        &mut self,
        block_id: BlockId,
        offset: usize,
        text: &str,
        bias: ravz_doc::kernel::Bias,
    ) {
        if let Some((_, s)) = self.blocks.iter_mut().find(|(id, _)| *id == block_id) {
            if let Some(m_idx) = s.find(self.marker) {
                let insert_at = if offset < m_idx {
                    offset
                } else if offset == m_idx {
                    match bias {
                        ravz_doc::kernel::Bias::Before => m_idx + self.marker.len_utf8(),
                        ravz_doc::kernel::Bias::After => m_idx,
                    }
                } else {
                    offset + self.marker.len_utf8()
                };
                s.insert_str(insert_at, text);
            } else {
                s.insert_str(offset, text);
            }
        }
    }

    pub fn apply_delete(&mut self, block_id: BlockId, start: usize, end: usize) {
        if let Some((_, s)) = self.blocks.iter_mut().find(|(id, _)| *id == block_id) {
            if let Some(m_idx) = s.find(self.marker) {
                let m_len = self.marker.len_utf8();
                let real_s = if start <= m_idx { start } else { start + m_len };
                let real_e = if end <= m_idx { end } else { end + m_len };
                if real_s <= m_idx && m_idx < real_e {
                    // Marker sat inside deleted range -> keep marker at `real_s`.
                    let before = &s[..real_s];
                    let after = &s[real_e..];
                    *s = format!("{before}{}{after}", self.marker);
                } else {
                    s.replace_range(real_s..real_e, "");
                }
            } else {
                s.replace_range(start..end, "");
            }
        }
    }

    pub fn apply_split(
        &mut self,
        old_id: BlockId,
        offset: usize,
        new_id: BlockId,
        bias: ravz_doc::kernel::Bias,
    ) {
        if let Some(idx) = self.blocks.iter().position(|(id, _)| *id == old_id) {
            let s = &self.blocks[idx].1;
            let split_at = if let Some(m_idx) = s.find(self.marker) {
                if offset < m_idx {
                    offset
                } else if offset == m_idx {
                    match bias {
                        ravz_doc::kernel::Bias::Before => m_idx + self.marker.len_utf8(),
                        ravz_doc::kernel::Bias::After => m_idx,
                    }
                } else {
                    offset + self.marker.len_utf8()
                }
            } else {
                offset
            };
            let left = s[..split_at].to_owned();
            let right = s[split_at..].to_owned();
            self.blocks[idx].1 = left;
            self.blocks.insert(idx + 1, (new_id, right));
        }
    }

    pub fn apply_merge(&mut self, target_id: BlockId, source_id: BlockId) {
        let Some(src_idx) = self.blocks.iter().position(|(id, _)| *id == source_id) else {
            return;
        };
        let (_, src_str) = self.blocks.remove(src_idx);
        if let Some((_, tgt_str)) = self.blocks.iter_mut().find(|(id, _)| *id == target_id) {
            tgt_str.push_str(&src_str);
        }
    }

    #[must_use]
    pub fn locate(&self) -> Option<ravz_doc::kernel::TextPosition> {
        for (id, s) in &self.blocks {
            if let Some(byte_off) = s.find(self.marker) {
                return Some(ravz_doc::kernel::TextPosition::new(*id, byte_off));
            }
        }
        None
    }
}

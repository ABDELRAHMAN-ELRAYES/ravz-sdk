//! Platform-neutral chord grammar, multi-chord sequences, and keybinding contributions
//! (`Phase 5 §9.3`, `EXT-010`).

use ravz_doc::codes;
use ravz_editor::plugins::{KeyPlatform, KeyStroke};

use crate::contributions::schema::validate_namespaced_contribution_id;
use crate::contributions::templates::WhenCondition;
use crate::diagnostics::ExtDiag;

const NAMED_KEYS: &[&str] = &[
    "Enter",
    "Tab",
    "Escape",
    "Backspace",
    "Delete",
    "Space",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
];

/// One parsed keyboard chord (`Mod+Shift+K`, etc.).
/// `Mod` binds to `Meta` (`Cmd`) on Apple platforms and `Ctrl` on non-Apple platforms (`§9.3`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Chord {
    pub primary_mod: bool,
    pub ctrl: bool,
    pub meta: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: String,
}

impl Chord {
    /// Parses a single chord string (`1..=32` ASCII bytes).
    pub fn parse(raw: &str, ext_id: &str) -> Result<Self, ExtDiag> {
        if raw.is_empty() || raw.len() > 32 || !raw.is_ascii() {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                format!("chord '{raw}' must be 1..=32 ASCII bytes"),
            ));
        }
        let parts: Vec<&str> = raw.split('+').collect();
        let (key_raw, mods) = parts
            .split_last()
            .ok_or_else(|| ExtDiag::error(codes::EXT_008, ext_id, "empty chord"))?;

        let mut c = Self {
            primary_mod: false,
            ctrl: false,
            meta: false,
            alt: false,
            shift: false,
            key: String::new(),
        };
        for m in mods {
            let slot = match *m {
                "Mod" => &mut c.primary_mod,
                "Ctrl" => &mut c.ctrl,
                "Meta" => &mut c.meta,
                "Alt" => &mut c.alt,
                "Shift" => &mut c.shift,
                other => {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        format!("unknown modifier '{other}' in chord '{raw}'"),
                    ))
                }
            };
            if *slot {
                return Err(ExtDiag::error(
                    codes::EXT_008,
                    ext_id,
                    format!("duplicate modifier '{m}' in chord '{raw}'"),
                ));
            }
            *slot = true;
        }

        c.key = if key_raw.len() == 1 {
            let ch = key_raw.as_bytes()[0];
            if !(ch.is_ascii_alphanumeric() || b"[]\\;',./-=`".contains(&ch)) {
                return Err(ExtDiag::error(
                    codes::EXT_008,
                    ext_id,
                    format!("unsupported single-char key '{key_raw}'"),
                ));
            }
            key_raw.to_ascii_uppercase()
        } else if NAMED_KEYS.contains(key_raw) {
            (*key_raw).to_owned()
        } else {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                format!("unknown named key '{key_raw}'"),
            ));
        };

        // Bare printable keys without Ctrl/Meta/Alt/Mod would hijack ordinary typing.
        if !(c.primary_mod || c.ctrl || c.meta || c.alt) && key_raw.len() == 1 {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                format!("printable key '{key_raw}' requires Mod, Ctrl, Meta, or Alt modifier"),
            ));
        }

        Ok(c)
    }

    #[must_use]
    pub fn canonical_display(&self) -> String {
        let mut s = String::new();
        for (on, name) in [
            (self.primary_mod, "Mod"),
            (self.ctrl, "Ctrl"),
            (self.meta, "Meta"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
        ] {
            if on {
                s.push_str(name);
                s.push('+');
            }
        }
        s.push_str(&self.key);
        s
    }

    #[must_use]
    pub fn matches_stroke(&self, s: &KeyStroke, platform: KeyPlatform) -> bool {
        let apple = platform == KeyPlatform::Apple;
        let want_ctrl = self.ctrl || (self.primary_mod && !apple);
        let want_meta = self.meta || (self.primary_mod && apple);
        let sk = if s.key.len() == 1 {
            s.key.to_ascii_uppercase()
        } else {
            s.key.clone()
        };
        s.ctrl == want_ctrl
            && s.meta == want_meta
            && s.alt == self.alt
            && s.shift == self.shift
            && sk == self.key
    }
}

/// Platform-neutral 1- or 2-chord shortcut sequence (`Mod+K Mod+B` or `Mod+Shift+A`, `§9.3`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ChordSequence {
    pub chords: Vec<Chord>,
}

impl ChordSequence {
    pub fn parse(raw: &str, ext_id: &str) -> Result<Self, ExtDiag> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                "chord sequence cannot be empty",
            ));
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() > 2 {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                "chord sequence allows at most 2 chords",
            ));
        }
        let mut chords = Vec::with_capacity(parts.len());
        for p in parts {
            chords.push(Chord::parse(p, ext_id)?);
        }
        Ok(Self { chords })
    }

    #[must_use]
    pub fn canonical_display(&self) -> String {
        self.chords
            .iter()
            .map(Chord::canonical_display)
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[must_use]
    pub fn matches_strokes(&self, strokes: &[KeyStroke], platform: KeyPlatform) -> bool {
        if self.chords.len() != strokes.len() {
            return false;
        }
        self.chords
            .iter()
            .zip(strokes.iter())
            .all(|(c, s)| c.matches_stroke(s, platform))
    }
}

/// Validated keybinding contribution (`§9.3`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtKeybindingSpec {
    pub id: String,
    pub chord: ChordSequence,
    pub command_id: String,
    pub when: WhenCondition,
}

impl ExtKeybindingSpec {
    #[must_use]
    pub fn matches_strokes(&self, strokes: &[KeyStroke], platform: KeyPlatform) -> bool {
        self.chord.matches_strokes(strokes, platform)
    }

    pub fn validate(&self, ext_id: &str, first_party: bool) -> Result<(), ExtDiag> {
        validate_namespaced_contribution_id(ext_id, &self.id, first_party)?;
        if self.chord.chords.is_empty() || self.chord.chords.len() > 2 {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                "keybinding must contain 1 or 2 chords",
            )
            .with_contribution(&self.id));
        }
        if self.command_id.trim().is_empty() {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                "keybinding command_id cannot be empty",
            )
            .with_contribution(&self.id));
        }
        self.when.validate(ext_id, 0)
    }
}

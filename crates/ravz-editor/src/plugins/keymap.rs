//! Platform-neutral [`Keymap`] data table with `Mod` normalization and duplicate detection
//! (`ADR-E09` / Section 14.4).

use std::collections::BTreeMap;

use ravz_doc::richtext::MarkKind;

use crate::commands::Command;
use crate::error::EditorError;

/// Host OS modifier convention injected by the platform adapter.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum KeyPlatform {
    /// macOS / iOS (`Mod` maps to `meta` / Command).
    Apple,
    /// Windows / Linux / Android (`Mod` maps to `ctrl`).
    Standard,
}

/// Raw hardware keyboard event reported by an adapter.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KeyStroke {
    pub key: String,
    pub ctrl: bool,
    pub meta: bool,
    pub alt: bool,
    pub shift: bool,
}

/// Normalized platform-independent key chord (`Mod` resolved via [`KeyPlatform`]).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct KeyChord {
    pub key: String,
    pub primary_mod: bool,
    pub secondary_mod: bool,
    pub alt: bool,
    pub shift: bool,
}

impl KeyChord {
    #[must_use]
    pub fn from_stroke(stroke: &KeyStroke, platform: KeyPlatform) -> Self {
        let (primary_mod, secondary_mod) = match platform {
            KeyPlatform::Apple => (stroke.meta, stroke.ctrl),
            KeyPlatform::Standard => (stroke.ctrl, stroke.meta),
        };
        let norm_key = if stroke.key.len() == 1 {
            stroke.key.to_ascii_lowercase()
        } else {
            stroke.key.clone()
        };
        Self {
            key: norm_key,
            primary_mod,
            secondary_mod,
            alt: stroke.alt,
            shift: stroke.shift,
        }
    }

    #[must_use]
    pub fn mod_key(key: &str, shift: bool) -> Self {
        Self {
            key: if key.len() == 1 {
                key.to_ascii_lowercase()
            } else {
                key.to_owned()
            },
            primary_mod: true,
            secondary_mod: false,
            alt: false,
            shift,
        }
    }

    #[must_use]
    pub fn plain_key(key: &str, shift: bool) -> Self {
        Self {
            key: key.to_owned(),
            primary_mod: false,
            secondary_mod: false,
            alt: false,
            shift,
        }
    }

    #[must_use]
    pub fn display_chord(&self) -> String {
        let mut parts = Vec::new();
        if self.primary_mod {
            parts.push("Mod");
        }
        if self.secondary_mod {
            parts.push("Secondary");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        parts.push(&self.key);
        parts.join("+")
    }
}

/// Data-only shortcut table mapping normalized [`KeyChord`]s to [`Command`] templates.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Keymap {
    bindings: BTreeMap<KeyChord, Command>,
}

impl Keymap {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bindings: BTreeMap::new(),
        }
    }

    /// Registers a binding, failing with `PLG-DUPLICATE-KEYBINDING` if `chord` is already bound.
    pub fn bind(&mut self, chord: KeyChord, command: Command) -> Result<(), EditorError> {
        if self.bindings.contains_key(&chord) {
            return Err(EditorError::DuplicateKeybinding {
                chord: chord.display_chord(),
            });
        }
        self.bindings.insert(chord, command);
        Ok(())
    }

    #[must_use]
    pub fn resolve(&self, stroke: &KeyStroke, platform: KeyPlatform) -> Option<&Command> {
        let chord = KeyChord::from_stroke(stroke, platform);
        self.bindings.get(&chord)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    /// Default shortcut keymap (`Mod+B`, `Mod+I`, `Mod+U`, `Mod+Z`, `Mod+Shift+Z`, `Enter`,
    /// `Backspace`, `Delete`).
    pub fn with_defaults() -> Result<Self, EditorError> {
        let mut km = Self::new();
        km.bind(
            KeyChord::mod_key("b", false),
            Command::ToggleMark {
                mark: MarkKind::Bold,
            },
        )?;
        km.bind(
            KeyChord::mod_key("i", false),
            Command::ToggleMark {
                mark: MarkKind::Italic,
            },
        )?;
        km.bind(
            KeyChord::mod_key("u", false),
            Command::ToggleMark {
                mark: MarkKind::Underline,
            },
        )?;
        km.bind(KeyChord::mod_key("z", false), Command::Undo)?;
        km.bind(KeyChord::mod_key("z", true), Command::Redo)?;
        km.bind(
            KeyChord::plain_key("Enter", false),
            Command::SplitBlockAtSelection,
        )?;
        km.bind(
            KeyChord::plain_key("Backspace", false),
            Command::DeleteBackward,
        )?;
        km.bind(KeyChord::plain_key("Delete", false), Command::DeleteForward)?;
        Ok(km)
    }
}

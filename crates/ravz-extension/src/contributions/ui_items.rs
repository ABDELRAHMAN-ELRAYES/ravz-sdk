//! Toolbar, menu, and group UI item declarations as plain data (`Phase 5 §9.5`, `ADR-X02`).
//!
//! Never carries HTML/markup; requires a non-empty `accessible_name` (`EXT-008`); hides items
//! whose backing command is missing or quarantined (emitting a diagnostic instead of rendering
//! an inert button).

use ravz_doc::codes;

use crate::contributions::schema::validate_namespaced_contribution_id;
use crate::contributions::templates::WhenCondition;
use crate::diagnostics::ExtDiag;
use crate::limits::ExtensionLimits;

/// Platform applicability tag (`§9.9`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[non_exhaustive]
pub enum PlatformTarget {
    Web,
    Ios,
    Android,
    ReactNative,
    Flutter,
    Desktop,
}

impl PlatformTarget {
    pub const ALL: &[Self] = &[
        Self::Web,
        Self::Ios,
        Self::Android,
        Self::ReactNative,
        Self::Flutter,
        Self::Desktop,
    ];

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "web" => Some(Self::Web),
            "ios" => Some(Self::Ios),
            "android" => Some(Self::Android),
            "react-native" => Some(Self::ReactNative),
            "flutter" => Some(Self::Flutter),
            "desktop" => Some(Self::Desktop),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Ios => "ios",
            Self::Android => "android",
            Self::ReactNative => "react-native",
            Self::Flutter => "flutter",
            Self::Desktop => "desktop",
        }
    }
}

/// UI contribution item kind (`§9.5`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[non_exhaustive]
pub enum UiItemKind {
    Button,
    Toggle,
    Dropdown,
    MenuItem,
    Separator,
    Group,
}

impl UiItemKind {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "button" => Some(Self::Button),
            "toggle" => Some(Self::Toggle),
            "dropdown" => Some(Self::Dropdown),
            "menu_item" => Some(Self::MenuItem),
            "separator" => Some(Self::Separator),
            "group" => Some(Self::Group),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::Toggle => "toggle",
            Self::Dropdown => "dropdown",
            Self::MenuItem => "menu_item",
            Self::Separator => "separator",
            Self::Group => "group",
        }
    }

    #[must_use]
    pub const fn requires_command(self) -> bool {
        matches!(self, Self::Button | Self::Toggle | Self::MenuItem)
    }
}

/// Declarative UI item specification (`§9.5`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtUiItemSpec {
    pub id: String,
    pub kind: UiItemKind,
    pub command_id: Option<String>,
    pub label: String,
    pub i18n_key: Option<String>,
    pub accessible_name: String,
    pub tooltip: Option<String>,
    pub icon: Option<String>,
    pub group: String,
    pub order: i32,
    pub visible_when: WhenCondition,
    pub platforms: Vec<PlatformTarget>,
}

impl ExtUiItemSpec {
    pub fn validate(
        &self,
        ext_id: &str,
        first_party: bool,
        limits: &ExtensionLimits,
    ) -> Result<(), ExtDiag> {
        validate_namespaced_contribution_id(ext_id, &self.id, first_party)?;
        if self.accessible_name.trim().is_empty() {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                format!("UI item '{}' is missing required accessible_name", self.id),
            )
            .with_contribution(&self.id));
        }
        for s in [
            Some(self.label.as_str()),
            Some(self.accessible_name.as_str()),
            self.i18n_key.as_deref(),
            self.tooltip.as_deref(),
            self.icon.as_deref(),
            Some(self.group.as_str()),
        ]
        .into_iter()
        .flatten()
        {
            if s.len() > limits.max_string_bytes || s.contains('\0') {
                return Err(ExtDiag::error(
                    codes::LIM_EXT_STRING,
                    ext_id,
                    "UI item string exceeds max_string_bytes or contains NUL",
                )
                .with_contribution(&self.id));
            }
        }
        if self.kind.requires_command()
            && self
                .command_id
                .as_deref()
                .map_or(true, |c| c.trim().is_empty())
        {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                format!(
                    "UI item '{}' of kind '{}' must reference a non-empty command_id",
                    self.id,
                    self.kind.as_str()
                ),
            )
            .with_contribution(&self.id));
        }
        self.visible_when.validate(ext_id, 0)?;
        Ok(())
    }
}

/// Snapshot of a resolved, visible UI item returned by the query API (`§9.5`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ResolvedUiItem {
    pub id: String,
    pub extension_id: String,
    pub kind: UiItemKind,
    pub command_id: Option<String>,
    pub label: String,
    pub i18n_key: Option<String>,
    pub accessible_name: String,
    pub tooltip: Option<String>,
    pub icon: Option<String>,
    pub group: String,
    pub order: i32,
    pub enabled: bool,
    pub active: bool,
    /// Derived from the keymap table (`§9.3` — single owner).
    pub shortcut_hint: Option<String>,
}

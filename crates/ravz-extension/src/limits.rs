//! Registered, bounded limits for the extension host (`LIM-EXT-*`, Phase 5 §19.2).

/// Hard ceilings applied to every manifest and registry operation. No partial state is left behind
/// when a limit trips: validation happens before any contribution becomes live.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtensionLimits {
    pub max_extensions: usize,
    pub max_manifest_bytes: usize,
    pub max_json_depth: usize,
    pub max_contributions_per_kind: usize,
    pub max_string_bytes: usize,
    pub max_template_steps: usize,
    pub max_pattern_bytes: usize,
    pub max_pattern_window: usize,
    pub max_input_rules_total: usize,
    pub max_dependency_depth: usize,
    pub max_dependencies: usize,
    pub max_diagnostics: usize,
    pub max_ui_items: usize,
    pub max_handlers: usize,
}

impl Default for ExtensionLimits {
    fn default() -> Self {
        Self {
            max_extensions: 64,
            max_manifest_bytes: 256 * 1024,
            max_json_depth: 16,
            max_contributions_per_kind: 128,
            max_string_bytes: 256,
            max_template_steps: 16,
            max_pattern_bytes: 128,
            max_pattern_window: 64,
            max_input_rules_total: 256,
            max_dependency_depth: 16,
            max_dependencies: 32,
            max_diagnostics: 1024,
            max_ui_items: 256,
            max_handlers: 32,
        }
    }
}

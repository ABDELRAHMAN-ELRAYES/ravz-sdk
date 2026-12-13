# Toolbar Configuration Guide

**Purpose:** Configure built-in presets, removals, reordering, groups, separators, custom items, overflow, and extension UI items (`ADR-K04`, `ADR-K05`).

## Presets & Built-in Identifiers

`toolbar` accepts `false`, `'default'`, `'minimal'`, `'compact'`, or a `ToolbarConfigObject` (`preset`, `items`, `remove`, `placement`, `overflow`, `readOnly`, `selectionToolbar`).

## Pure Resolution Rules (`resolveToolbar`)

1. **Unsupported = omitted:** Missing schema features (`alignment` on built-in schema, `image` without `assets`) are never rendered.
2. **Unavailable = disabled with reason:** Supported controls whose command cannot run stay keyboard-focusable (`aria-disabled="true"`) with a localized refusal reason.
3. **Three-state toggles:** Formatting toggles reflect `'on'`, `'off'`, and `'mixed'` (`aria-pressed="mixed"`) from engine `partialMarks`.
4. **Monotonic priority overflow:** Wider containers strictly display a superset of controls shown in narrower containers.
5. **JSON-serializable subset:** `SerializableToolbarConfig` excludes functions and React nodes for safe database/API persistence.

# Icons Guide (`@ravz/icons` & `IconProvider`)

**Purpose:** Use, replace, mirror, and extend Ravz SDK's 42 internal Lucide (`ISC`) icons (`ADR-K03`).

## Replacement Slot

Pass `icons` to `<RavzEditor>` or wrap composed UI in `<IconProvider icons={...}>`:
- Partial replacement falls back to built-in icons.
- Full replacement via `createIconSet(overrides)`.
- Invalid overrides fall back gracefully with a development warning.
- RTL mirroring defaults to `contracts/icons/manifest.json` (`mirrorInRtl`) and can be overridden per icon.
- Extension icons accept only built-in `IconName` or validated `SafeIconPathSpec` (`validateSafeIconPathData`), never raw SVG/HTML markup.

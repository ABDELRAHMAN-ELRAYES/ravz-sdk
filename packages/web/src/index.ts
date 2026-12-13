/**
 * `@ravz/web` framework-free browser DOM adapter public entrypoint (`§5`, `§6`, `§14.1`).
 *
 * Every exported value and type is explicitly tiered (`stable` or `experimental`) in
 * `contracts/api/tiers.json` and guarded by `tools/api-snapshot/verify-snapshots.mjs`.
 */

export {
  DEFAULT_ENGLISH_MESSAGES,
  type MessageCatalog,
} from './a11y/messages';
export {
  DOM_CONTRACT_ATTRIBUTES,
  FUNCTIONAL_STYLE_CONTRACT,
  resolveBlockTagName,
  resolveInlineRoleTag,
} from './contract/attributes';
export {
  detectWebCapabilities,
  type WebSurfaceCapabilities,
} from './env/dom';
export {
  fromFixedPxQ26_6,
  toFixedPxQ26_6,
  type LogicalSelectionRect,
  type ScrollIntoViewOptions,
  type WebGeometryPort,
} from './geometry/port';
export {
  DEFAULT_MAX_CLIPBOARD_BYTES,
  RAVZ_SLICE_MIME,
  nativeSliceClipboardCodec,
  plainTextClipboardCodec,
  type ClipboardCodec,
  type DecodedClipboardIntent,
  type ExportedSelectionPayload,
} from './input/clipboard';
export { RAVZ_BLOCK_DRAG_MIME } from './input/dnd';
export type {
  FileIntake,
  FileIntakeHandler,
} from './input/files';
export {
  normalizeKeyboardEventToChord,
  type TabKeyPolicy,
} from './input/keyboard';
export type {
  IslandHostAdapter,
  MountedIslandInstance,
} from './islands/host';
export type {
  AssetResolution,
  AssetResolver,
} from './renderer/dom-renderer';
export {
  sanitizeAssetUrl,
  sanitizeLinkUrl,
  type UrlSecurityPolicy,
} from './security/url-policy';
export {
  createSurface,
  type AccessibleSurfaceName,
  type PlatformAssistOptions,
  type Surface,
  type SurfaceFocusOptions,
  type SurfaceOptions,
  type WebDiagnosticEvent,
} from './surface/surface';
export type {
  TelemetryEntry,
  TelemetryOptions,
  TelemetrySink,
  TelemetrySpanName,
} from './telemetry/marks';

/** @public */
export type WebExportTier = 'stable' | 'experimental' | 'internal';

/** @public */
export const WEB_EXPORT_MANIFEST: ReadonlyArray<{
  readonly symbol: string;
  readonly tier: WebExportTier;
}> = Object.freeze([
  { symbol: 'DOM_CONTRACT_ATTRIBUTES', tier: 'stable' },
  { symbol: 'FUNCTIONAL_STYLE_CONTRACT', tier: 'stable' },
  { symbol: 'DEFAULT_ENGLISH_MESSAGES', tier: 'stable' },
  { symbol: 'DEFAULT_MAX_CLIPBOARD_BYTES', tier: 'stable' },
  { symbol: 'RAVZ_SLICE_MIME', tier: 'stable' },
  { symbol: 'RAVZ_BLOCK_DRAG_MIME', tier: 'stable' },
  { symbol: 'WEB_EXPORT_MANIFEST', tier: 'stable' },
  { symbol: 'createSurface', tier: 'stable' },
  { symbol: 'detectWebCapabilities', tier: 'stable' },
  { symbol: 'resolveBlockTagName', tier: 'stable' },
  { symbol: 'resolveInlineRoleTag', tier: 'stable' },
  { symbol: 'sanitizeLinkUrl', tier: 'stable' },
  { symbol: 'sanitizeAssetUrl', tier: 'stable' },
  { symbol: 'toFixedPxQ26_6', tier: 'stable' },
  { symbol: 'fromFixedPxQ26_6', tier: 'stable' },
  { symbol: 'normalizeKeyboardEventToChord', tier: 'stable' },
  { symbol: 'nativeSliceClipboardCodec', tier: 'experimental' },
  { symbol: 'plainTextClipboardCodec', tier: 'experimental' },
]);

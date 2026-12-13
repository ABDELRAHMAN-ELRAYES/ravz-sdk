import type { SafeIconPathSpec } from './types';

const SAFE_VIEWBOX_RE = /^0\s+0\s+(\d{1,3})\s+(\d{1,3})$/;
const SAFE_PATH_D_RE = /^[0-9eE.,\-\sMmLlHhVvCcSsQqTtAaZz]+$/;
const MAX_EXTENSION_PATHS = 16;
const MAX_PATH_CHARS = 1024;

/**
 * Validates extension-contributed icon path data (`§8.3`, `§16.4`).
 * Rejects any markup, scripts, event handlers, or invalid SVG path syntax.
 * @public
 */
export function validateSafeIconPathData(input: unknown): SafeIconPathSpec | null {
  if (!input || typeof input !== 'object') return null;
  const candidate = input as Record<string, unknown>;
  const viewBox = typeof candidate.viewBox === 'string' ? candidate.viewBox.trim() : '0 0 24 24';
  if (!SAFE_VIEWBOX_RE.test(viewBox)) return null;

  const rawPaths = candidate.paths;
  if (!Array.isArray(rawPaths) || rawPaths.length === 0 || rawPaths.length > MAX_EXTENSION_PATHS) {
    return null;
  }

  const paths: string[] = [];
  for (const item of rawPaths) {
    if (typeof item !== 'string') return null;
    const trimmed = item.trim();
    if (trimmed.length === 0 || trimmed.length > MAX_PATH_CHARS) return null;
    if (!SAFE_PATH_D_RE.test(trimmed)) return null;
    paths.push(trimmed);
  }

  return Object.freeze({
    viewBox,
    paths: Object.freeze(paths),
    mirrorInRtl: candidate.mirrorInRtl === true,
  });
}

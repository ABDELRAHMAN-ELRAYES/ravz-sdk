/**
 * Browser URL scheme allowlist, safe navigation attributes, and prototype-pollution guards
 * (`@ravz/web/src/security/url-policy.ts`, §12.2–§12.3, ADR-W10).
 */

/** @public */
export interface UrlSecurityPolicy {
  readonly allowedLinkSchemes?: readonly string[] | undefined;
  readonly allowedImageSchemes?: readonly string[] | undefined;
  readonly allowRelativeUrls?: boolean | undefined;
  readonly defaultLinkRel?: string | undefined;
  readonly defaultLinkTarget?: '_blank' | '_self' | null | undefined;
}

const DEFAULT_LINK_SCHEMES: ReadonlySet<string> = new Set(['https:', 'http:', 'mailto:', 'tel:']);
const DEFAULT_IMAGE_SCHEMES: ReadonlySet<string> = new Set(['https:', 'http:', 'blob:']);
const SAFE_DATA_IMAGE_RE = /^data:image\/(?:png|jpeg|jpg|gif|webp|avif);base64,[A-Za-z0-9+/=]+$/i;
const DANGEROUS_KEY_NAMES = new Set(['__proto__', 'constructor', 'prototype']);

function stripAsciiControlAndWhitespace(raw: string): string {
  let out = '';
  for (let i = 0; i < raw.length; i++) {
    const code = raw.charCodeAt(i);
    if (code <= 0x20 || code === 0x7f) continue;
    out += raw[i];
  }
  return out;
}

/**
 * Validates an untrusted link `href` against the closed scheme allowlist (`ADR-W10`).
 * Returns normalized safe URL string, or `null` if unsafe/disallowed.
 * @public
 */
export function sanitizeLinkUrl(rawHref: unknown, policy?: UrlSecurityPolicy): string | null {
  if (typeof rawHref !== 'string') return null;
  const trimmed = rawHref.trim();
  if (trimmed.length === 0 || trimmed.length > 4096 || trimmed.includes('\0')) {
    return null;
  }
  const squashed = stripAsciiControlAndWhitespace(trimmed);
  const allowRelative = policy?.allowRelativeUrls ?? true;

  if (
    allowRelative &&
    (squashed.startsWith('#') || (squashed.startsWith('/') && !squashed.startsWith('//')))
  ) {
    return trimmed;
  }

  const schemeMatch = squashed.match(/^([a-zA-Z][a-zA-Z0-9+.-]*:)/);
  if (!schemeMatch) {
    return null;
  }
  const scheme = schemeMatch[1]!.toLowerCase();
  const allowed = policy?.allowedLinkSchemes
    ? new Set(policy.allowedLinkSchemes.map((s) => (s.endsWith(':') ? s.toLowerCase() : `${s.toLowerCase()}:`)))
    : DEFAULT_LINK_SCHEMES;

  if (!allowed.has(scheme)) {
    return null;
  }
  return trimmed;
}

/**
 * Validates an image/asset URL returned by host `resolveAsset` (`ADR-W10`).
 * Never allows `javascript:`, `vbscript:`, `data:text/html`, or `data:image/svg+xml`.
 * @public
 */
export function sanitizeAssetUrl(rawUrl: unknown, policy?: UrlSecurityPolicy): string | null {
  if (typeof rawUrl !== 'string') return null;
  const trimmed = rawUrl.trim();
  if (trimmed.length === 0 || trimmed.length > 16384 || trimmed.includes('\0')) {
    return null;
  }
  const squashed = stripAsciiControlAndWhitespace(trimmed);
  if ((policy?.allowRelativeUrls ?? true) && squashed.startsWith('/') && !squashed.startsWith('//')) {
    return trimmed;
  }
  if (SAFE_DATA_IMAGE_RE.test(squashed)) {
    return trimmed;
  }
  const schemeMatch = squashed.match(/^([a-zA-Z][a-zA-Z0-9+.-]*:)/);
  if (!schemeMatch) return null;
  const scheme = schemeMatch[1]!.toLowerCase();
  const allowed = policy?.allowedImageSchemes
    ? new Set(policy.allowedImageSchemes.map((s) => (s.endsWith(':') ? s.toLowerCase() : `${s.toLowerCase()}:`)))
    : DEFAULT_IMAGE_SCHEMES;
  return allowed.has(scheme) ? trimmed : null;
}

/**
 * Copies untrusted option/attribute dictionaries into a null-prototype object while stripping
 * `__proto__`, `constructor`, and `prototype` keys (§12.2).
 */
export function cloneNullProtoRecord<T = unknown>(
  input: Readonly<Record<string, T>> | null | undefined,
): Record<string, T> {
  const out: Record<string, T> = Object.create(null) as Record<string, T>;
  if (!input || typeof input !== 'object') return out;
  for (const key of Object.keys(input)) {
    if (DANGEROUS_KEY_NAMES.has(key)) continue;
    out[key] = input[key] as T;
  }
  return out;
}

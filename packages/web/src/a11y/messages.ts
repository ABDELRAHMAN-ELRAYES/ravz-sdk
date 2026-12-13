/**
 * Typed Internationalization Message Catalog for announcements and fallback accessible labels
 * (`@ravz/web/src/a11y/messages.ts`, §11.2, §11.5).
 *
 * Uses parameterized formatter functions (never ad-hoc string concatenation in UI logic) and
 * provides a deterministic pseudo-locale generator to prove zero hardcoded strings in tests.
 */

/** @public */
export interface MessageCatalog {
  readonly commandApplied: (params: { readonly commandName: string }) => string;
  readonly undoApplied: () => string;
  readonly redoApplied: () => string;
  readonly modeChanged: (params: { readonly readOnly: boolean }) => string;
  readonly unsupportedBlockLabel: (params: { readonly kind: string }) => string;
  readonly islandDefaultLabel: (params: { readonly kind: string }) => string;
  readonly imageMissingAltLabel: () => string;
  readonly moreActionsLabel: () => string;
  readonly closeDialogLabel: () => string;
  readonly diagnosticWarning: (params: { readonly code: string }) => string;
}

/** @public */
export const DEFAULT_ENGLISH_MESSAGES: MessageCatalog = Object.freeze<MessageCatalog>({
  commandApplied: ({ commandName }: { readonly commandName: string }) => `Applied ${commandName}`,
  undoApplied: () => 'Undid last change',
  redoApplied: () => 'Redid change',
  modeChanged: ({ readOnly }: { readonly readOnly: boolean }) =>
    readOnly ? 'Editor switched to read-only' : 'Editor switched to editable',
  unsupportedBlockLabel: ({ kind }: { readonly kind: string }) => `Unsupported content block (${kind})`,
  islandDefaultLabel: ({ kind }: { readonly kind: string }) => `Embedded block (${kind})`,
  imageMissingAltLabel: () => 'Image',
  moreActionsLabel: () => 'More actions',
  closeDialogLabel: () => 'Close dialog',
  diagnosticWarning: ({ code }: { readonly code: string }) => `Editor notice (${code})`,
});

export function resolveMessageCatalog(overrides?: Partial<MessageCatalog>): MessageCatalog {
  if (!overrides) return DEFAULT_ENGLISH_MESSAGES;
  return Object.freeze({
    commandApplied: overrides.commandApplied ?? DEFAULT_ENGLISH_MESSAGES.commandApplied,
    undoApplied: overrides.undoApplied ?? DEFAULT_ENGLISH_MESSAGES.undoApplied,
    redoApplied: overrides.redoApplied ?? DEFAULT_ENGLISH_MESSAGES.redoApplied,
    modeChanged: overrides.modeChanged ?? DEFAULT_ENGLISH_MESSAGES.modeChanged,
    unsupportedBlockLabel: overrides.unsupportedBlockLabel ?? DEFAULT_ENGLISH_MESSAGES.unsupportedBlockLabel,
    islandDefaultLabel: overrides.islandDefaultLabel ?? DEFAULT_ENGLISH_MESSAGES.islandDefaultLabel,
    imageMissingAltLabel: overrides.imageMissingAltLabel ?? DEFAULT_ENGLISH_MESSAGES.imageMissingAltLabel,
    moreActionsLabel: overrides.moreActionsLabel ?? DEFAULT_ENGLISH_MESSAGES.moreActionsLabel,
    closeDialogLabel: overrides.closeDialogLabel ?? DEFAULT_ENGLISH_MESSAGES.closeDialogLabel,
    diagnosticWarning: overrides.diagnosticWarning ?? DEFAULT_ENGLISH_MESSAGES.diagnosticWarning,
  });
}

const PSEUDO_MAP: Readonly<Record<string, string>> = {
  a: 'å',
  b: 'ƀ',
  c: 'ç',
  d: 'ð',
  e: 'é',
  f: 'ƒ',
  g: 'ğ',
  h: 'ĥ',
  i: 'î',
  k: 'ķ',
  l: 'ļ',
  m: 'ɱ',
  n: 'ñ',
  o: 'ö',
  p: 'þ',
  r: 'ř',
  s: 'š',
  t: 'ţ',
  u: 'ü',
  v: 'ṽ',
  w: 'ŵ',
  y: 'ý',
  z: 'ž',
};

function pseudoize(text: string): string {
  let out = '⟦';
  for (let i = 0; i < text.length; i++) {
    const ch = text[i]!;
    const lower = ch.toLowerCase();
    const mapped = PSEUDO_MAP[lower];
    out += mapped ? (ch === lower ? mapped : mapped.toUpperCase()) : ch;
  }
  return `${out}⟧`;
}

/**
 * Generates a deterministic `[⟦...⟧]` pseudo-localized catalog for testing that zero user-facing
 * strings are hardcoded outside `MessageCatalog` (§11.5).
 * @experimental
 */
export function createPseudoLocaleMessages(): MessageCatalog {
  return Object.freeze<MessageCatalog>({
    commandApplied: ({ commandName }: { readonly commandName: string }) => pseudoize(`Applied ${commandName}`),
    undoApplied: () => pseudoize('Undid last change'),
    redoApplied: () => pseudoize('Redid change'),
    modeChanged: ({ readOnly }: { readonly readOnly: boolean }) => pseudoize(readOnly ? 'Read-only' : 'Editable'),
    unsupportedBlockLabel: ({ kind }: { readonly kind: string }) => pseudoize(`Unsupported (${kind})`),
    islandDefaultLabel: ({ kind }: { readonly kind: string }) => pseudoize(`Island (${kind})`),
    imageMissingAltLabel: () => pseudoize('Image'),
    moreActionsLabel: () => pseudoize('More actions'),
    closeDialogLabel: () => pseudoize('Close dialog'),
    diagnosticWarning: ({ code }: { readonly code: string }) => pseudoize(`Notice (${code})`),
  });
}

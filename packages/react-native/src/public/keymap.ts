import type { CommandInput } from '../types/wire';

/**
 * Keyboard shortcut binding resolving a key combination to an editor {@link CommandInput}.
 */
export interface KeyBinding {
  readonly key: string;
  readonly mod?: boolean | undefined;
  readonly shift?: boolean | undefined;
  readonly alt?: boolean | undefined;
  readonly command: CommandInput;
}

/**
 * Layered keyboard shortcut configuration (`userOverride` > `customExtension` > `builtinDefault`).
 */
export interface KeymapOverrides {
  readonly bindings?: readonly KeyBinding[] | undefined;
}

/** Normalized keyboard input shape evaluated by {@link KeymapResolver}. */
export interface KeyMatchInput {
  readonly key: string;
  readonly metaKey?: boolean | undefined;
  readonly ctrlKey?: boolean | undefined;
  readonly shiftKey?: boolean | undefined;
  readonly altKey?: boolean | undefined;
}

/** Documented default built-in formatting & block shortcuts (`§6.6`). */
export const BUILTIN_DEFAULT_KEYBINDINGS: readonly KeyBinding[] = [
  { key: 'b', mod: true, command: { type: 'ToggleMark', mark: 'bold' } },
  { key: 'i', mod: true, command: { type: 'ToggleMark', mark: 'italic' } },
  { key: 'u', mod: true, command: { type: 'ToggleMark', mark: 'underline' } },
  { key: 's', mod: true, shift: true, command: { type: 'ToggleMark', mark: 'strikethrough' } },
  { key: 'e', mod: true, command: { type: 'ToggleMark', mark: 'code' } },
  { key: 'd', mod: true, command: { type: 'DuplicateBlocks' } },
  { key: 'z', mod: true, command: { type: 'Undo' } },
  { key: 'z', mod: true, shift: true, command: { type: 'Redo' } },
  { key: 'y', mod: true, command: { type: 'Redo' } },
];

/** Canonicalizes a key combination (e.g. `Mod+Shift+k`) into a stable lookup key. */
export function normalizeKeyCombo(input: {
  key: string;
  mod?: boolean | undefined;
  shift?: boolean | undefined;
  alt?: boolean | undefined;
}): string {
  const parts: string[] = [];
  if (input.mod) parts.push('Mod');
  if (input.alt) parts.push('Alt');
  if (input.shift) parts.push('Shift');
  parts.push(input.key.length === 1 ? input.key.toLowerCase() : input.key);
  return parts.join('+');
}

/**
 * Deterministic 3-layer shortcut resolver enforcing `userOverride > customExtension > builtinDefault`.
 */
export class KeymapResolver {
  private readonly userMap = new Map<string, CommandInput>();
  private readonly extensionMap = new Map<string, CommandInput>();
  private readonly builtinMap = new Map<string, CommandInput>();

  constructor(options?: {
    userOverrides?: readonly KeyBinding[] | undefined;
    extensionBindings?: readonly KeyBinding[] | undefined;
    builtinDefaults?: readonly KeyBinding[] | undefined;
  }) {
    const defaults = options?.builtinDefaults ?? BUILTIN_DEFAULT_KEYBINDINGS;
    for (const b of defaults) {
      this.builtinMap.set(normalizeKeyCombo(b), b.command);
    }
    if (options?.extensionBindings) {
      for (const b of options.extensionBindings) {
        this.extensionMap.set(normalizeKeyCombo(b), b.command);
      }
    }
    if (options?.userOverrides) {
      for (const b of options.userOverrides) {
        this.userMap.set(normalizeKeyCombo(b), b.command);
      }
    }
  }

  /** Resolves a keyboard event against `userOverride > customExtension > builtinDefault`. */
  resolve(event: KeyMatchInput): CommandInput | null {
    const combo = normalizeKeyCombo({
      key: event.key,
      mod: Boolean(event.metaKey || event.ctrlKey),
      shift: Boolean(event.shiftKey),
      alt: Boolean(event.altKey),
    });
    return (
      this.userMap.get(combo) ??
      this.extensionMap.get(combo) ??
      this.builtinMap.get(combo) ??
      null
    );
  }
}

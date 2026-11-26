import type { KeyBinding } from './keymap';
import type {
  CustomBlockRendererComponent,
  InlineRendererComponent,
} from '../render/BlockRendererRegistry';
import { RavzSdkError } from '../types/wire';
import type { PropertyValueJson } from '../types/wire';

/** Normative React Native public TypeScript API version (`contracts/versions.json`). */
export const PUBLIC_API_VERSION = 1 as const;
/** Normative cross-FFI extension manifest ABI version (`contracts/versions.json`). */
export const EXTENSION_ABI_VERSION = 1 as const;

/** Typed schema definition for a custom block property or custom inline attribute. */
export type PropertyFieldInput =
  | { readonly name: string; readonly kind: 'boolean'; readonly required?: boolean; readonly default?: boolean }
  | {
      readonly name: string;
      readonly kind: 'integer';
      readonly required?: boolean;
      readonly min?: number;
      readonly max?: number;
      readonly default?: number;
    }
  | {
      readonly name: string;
      readonly kind: 'float';
      readonly required?: boolean;
      readonly min?: number;
      readonly max?: number;
      readonly default?: number;
    }
  | {
      readonly name: string;
      readonly kind: 'string';
      readonly required?: boolean;
      readonly maxBytes?: number;
      readonly default?: string;
    }
  | {
      readonly name: string;
      readonly kind: 'enum';
      readonly required?: boolean;
      readonly allowed: readonly string[];
      readonly default: string;
    }
  | {
      readonly name: string;
      readonly kind: 'safe_url';
      readonly required?: boolean;
      readonly default?: string;
    };

/** Declarative custom block extension specification (`EXT-001`, `ADR-X01`). */
export interface BlockExtensionSpec {
  readonly typeId: string;
  readonly textCapability: 'None' | 'PlainText' | 'RichText';
  readonly childConstraint?:
    | { readonly mode: 'Disallowed' | 'AnyRegistered' }
    | { readonly mode: 'OnlyTypes'; readonly allowed: readonly string[] }
    | undefined;
  readonly convertibleTo?: readonly string[] | undefined;
  readonly properties?: readonly PropertyFieldInput[] | undefined;
  readonly renderer?: CustomBlockRendererComponent | undefined;
}

/** Declarative custom inline node extension specification (`ADR-X04`). */
export interface InlineExtensionSpec {
  readonly kind: string;
  readonly attributes?: readonly PropertyFieldInput[] | undefined;
  readonly renderer?: InlineRendererComponent | undefined;
}

/** Declarative custom command registered with the Rust extension engine (`EXT-001`). */
export interface CommandExtensionSpec {
  readonly id: string;
  readonly action:
    | {
        readonly type: 'InsertBlockAfter';
        readonly blockType: string;
        readonly properties?: Record<string, PropertyValueJson> | undefined;
      }
    | {
        readonly type: 'InsertInlineNode';
        readonly kind: string;
        readonly attrs?: Record<string, boolean | number | string> | undefined;
      };
  readonly shortcut?: Omit<KeyBinding, 'command'> | undefined;
}

/** Bundle of extensions passed to {@link createEditor}. */
export interface EditorExtensionsInput {
  readonly blocks?: readonly BlockExtensionSpec[] | undefined;
  readonly inlines?: readonly InlineExtensionSpec[] | undefined;
  readonly commands?: readonly CommandExtensionSpec[] | undefined;
  readonly abiVersion?: number | undefined;
}

function assertNonCoreId(symbolKind: string, id: string): void {
  if (typeof id !== 'string' || id.trim().length === 0) {
    throw new RavzSdkError(
      'EXT-REG-INVALID-SCHEMA',
      `${symbolKind} identifier must be a non-empty string`,
    );
  }
  if (id.startsWith('core.')) {
    throw new RavzSdkError(
      'EXT-REG-RESERVED-PREFIX',
      `${symbolKind} identifier '${id}' cannot use reserved 'core.' prefix`,
    );
  }
}

/** Declares and validates a custom block extension for `createEditor({ extensions })`. */
export function defineBlockExtension(spec: BlockExtensionSpec): BlockExtensionSpec {
  assertNonCoreId('Block', spec.typeId);
  return spec;
}

/** Declares and validates a custom inline node extension for `createEditor({ extensions })`. */
export function defineInlineExtension(spec: InlineExtensionSpec): InlineExtensionSpec {
  assertNonCoreId('Inline node', spec.kind);
  return spec;
}

/** Declares and validates a custom declarative command for `createEditor({ extensions })`. */
export function defineCommand(spec: CommandExtensionSpec): CommandExtensionSpec {
  assertNonCoreId('Command', spec.id);
  return spec;
}

/**
 * Serializes typed extension specs into a bounded cross-FFI JSON manifest string.
 * Throws cleanly with `EXT-ABI-VERSION-MISMATCH` or `EXT-REG-RESERVED-PREFIX` on violation.
 */
export function buildExtensionManifest(extensions: EditorExtensionsInput): string {
  const rawAbi = (extensions as { readonly extensionAbiVersion?: unknown }).extensionAbiVersion;
  const abiVersion =
    extensions.abiVersion ?? (typeof rawAbi === 'number' ? rawAbi : EXTENSION_ABI_VERSION);
  if (abiVersion !== EXTENSION_ABI_VERSION) {
    throw new RavzSdkError(
      'EXT-ABI-VERSION-MISMATCH',
      `Unsupported extension ABI version ${abiVersion}; expected ${EXTENSION_ABI_VERSION}`,
    );
  }
  const blocks = (extensions.blocks ?? []).map((b) => {
    assertNonCoreId('Block', b.typeId);
    return {
      typeId: b.typeId,
      textCapability: b.textCapability,
      childConstraint: b.childConstraint ?? { mode: 'Disallowed' },
      convertibleTo: b.convertibleTo ?? [],
      properties: b.properties ?? [],
    };
  });
  const inlines = (extensions.inlines ?? []).map((i) => {
    assertNonCoreId('Inline node', i.kind);
    return {
      kind: i.kind,
      attributes: i.attributes ?? [],
    };
  });
  const commands = (extensions.commands ?? []).map((c) => {
    assertNonCoreId('Command', c.id);
    return {
      id: c.id,
      action: c.action,
    };
  });
  return JSON.stringify({
    extensionAbiVersion: abiVersion,
    blocks,
    inlines,
    commands,
  });
}

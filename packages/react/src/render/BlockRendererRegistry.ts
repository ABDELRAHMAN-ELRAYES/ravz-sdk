import type { ComponentType, ReactNode } from 'react';
import type { ClipboardController } from '../adapter/ClipboardController';
import type { RavzEditor } from '../public/createEditor';
import type { KeymapResolver } from '../public/keymap';
import type { EditorStore } from '../store/EditorStore';
import type { InteractionStore } from '../store/InteractionStore';
import type { EditorTheme } from '../theme/tokens';
import { RavzSdkError } from '../types/wire';
import type {
  BlockIdString,
  BlockSnapshot,
  CommandInput,
  MarkSnapshot,
  PropertyValueJson,
} from '../types/wire';

export const BUILTIN_BLOCK_TYPES = [
  'core.paragraph',
  'core.heading',
  'core.bullet_list_item',
  'core.numbered_list_item',
  'core.todo_item',
  'core.quote',
  'core.callout',
  'core.toggle',
  'core.divider',
  'core.image',
  'core.file',
  'core.code',
  'core.bookmark',
  'core.table',
] as const;

export interface BlockRendererProps {
  readonly block: BlockSnapshot;
  readonly store: EditorStore;
  readonly editor: RavzEditor;
  readonly clipboard: ClipboardController;
  readonly interactions: InteractionStore;
  readonly keymapResolver: KeymapResolver;
  readonly inlineRenderers?: InlineRendererRegistry | undefined;
  readonly readOnly: boolean;
  readonly isFocusBlock: boolean;
  readonly depth: number;
  readonly siblingIndex: number;
  readonly numberedRunIndex?: number | undefined;
  readonly dispatchCommand: (cmd: CommandInput) => void;
  readonly renderChildren: (parentId: BlockIdString, depth: number) => ReactNode;
  readonly onLinkPress?: ((href: string) => void) | undefined;
  readonly onNavigateAdjacentBlock?: ((blockId: string, direction: 'prev' | 'next') => boolean) | undefined;
}

export interface CustomBlockRendererActions {
  dispatchCommand(cmd: CommandInput): void;
  updateProperties(patch: Record<string, PropertyValueJson>): void;
  selectBlock(): void;
  duplicateBlock(): void;
  deleteBlock(): void;
  insertBlockAfter(blockType: string, properties?: Record<string, PropertyValueJson>): void;
  insertInlineNode(
    kind: string,
    attrs?: Record<string, boolean | number | string>,
  ): void;
}

export interface CustomBlockRendererProps {
  readonly block: BlockSnapshot;
  readonly selected?: boolean | undefined;
  readonly readOnly: boolean;
  readonly depth: number;
  readonly siblingIndex: number;
  readonly theme: EditorTheme;
  readonly actions: CustomBlockRendererActions;
  readonly renderChildren: (parentId: BlockIdString, depth: number) => ReactNode;
  readonly onLinkPress?: ((href: string) => void) | undefined;
}

export type BlockRendererComponent = ComponentType<BlockRendererProps>;
export type CustomBlockRendererComponent = ComponentType<CustomBlockRendererProps>;

export class BlockRendererRegistry {
  private readonly renderers = new Map<string, BlockRendererComponent>();
  private readonly customRenderers = new Map<string, CustomBlockRendererComponent>();
  private fallbackRenderer: BlockRendererComponent | null = null;
  private sealed = false;

  register(blockType: string, component: BlockRendererComponent): void {
    if (this.sealed) {
      throw new RavzSdkError(
        'API-REGISTRY-SEALED',
        `Cannot register block renderer '${blockType}' after editor registry is sealed`,
      );
    }
    this.renderers.set(blockType, component);
  }

  registerCustom(blockType: string, component: CustomBlockRendererComponent): void {
    if (this.sealed) {
      throw new RavzSdkError(
        'API-REGISTRY-SEALED',
        `Cannot register custom block renderer '${blockType}' after editor registry is sealed`,
      );
    }
    this.customRenderers.set(blockType, component);
  }

  setFallback(component: BlockRendererComponent): void {
    if (this.sealed) {
      throw new RavzSdkError(
        'API-REGISTRY-SEALED',
        'Cannot change fallback renderer after editor registry is sealed',
      );
    }
    this.fallbackRenderer = component;
  }

  seal(): void {
    this.sealed = true;
  }

  isSealed(): boolean {
    return this.sealed;
  }

  clone(): BlockRendererRegistry {
    const copy = new BlockRendererRegistry();
    for (const [k, v] of this.renderers.entries()) copy.renderers.set(k, v);
    for (const [k, v] of this.customRenderers.entries()) copy.customRenderers.set(k, v);
    copy.fallbackRenderer = this.fallbackRenderer;
    return copy;
  }

  resolveCustom(blockType: string): CustomBlockRendererComponent | null {
    return this.customRenderers.get(blockType) ?? null;
  }

  resolve(blockType: string): BlockRendererComponent | null {
    return this.renderers.get(blockType) ?? this.fallbackRenderer;
  }

  has(blockType: string): boolean {
    return this.renderers.has(blockType) || this.customRenderers.has(blockType);
  }

  listRegisteredTypes(): string[] {
    const keys = new Set<string>([
      ...this.renderers.keys(),
      ...this.customRenderers.keys(),
    ]);
    return Array.from(keys).sort();
  }
}

export interface InlineRendererProps {
  readonly kind: string;
  readonly attrs: Readonly<Record<string, boolean | number | string>>;
  readonly marks: readonly MarkSnapshot[];
  readonly readOnly: boolean;
  readonly theme: EditorTheme;
  readonly onLinkPress?: ((href: string) => void) | undefined;
}

export type InlineRendererComponent = ComponentType<InlineRendererProps>;

export class InlineRendererRegistry {
  private readonly renderers = new Map<string, InlineRendererComponent>();
  private sealed = false;

  register(kind: string, component: InlineRendererComponent): void {
    if (this.sealed) {
      throw new RavzSdkError(
        'API-REGISTRY-SEALED',
        `Cannot register inline renderer '${kind}' after editor registry is sealed`,
      );
    }
    this.renderers.set(kind, component);
  }

  seal(): void {
    this.sealed = true;
  }

  isSealed(): boolean {
    return this.sealed;
  }

  clone(): InlineRendererRegistry {
    const copy = new InlineRendererRegistry();
    for (const [k, v] of this.renderers.entries()) copy.renderers.set(k, v);
    return copy;
  }

  resolve(kind: string): InlineRendererComponent | null {
    return this.renderers.get(kind) ?? null;
  }

  has(kind: string): boolean {
    return this.renderers.has(kind);
  }

  listRegisteredTypes(): string[] {
    return Array.from(this.renderers.keys()).sort();
  }
}

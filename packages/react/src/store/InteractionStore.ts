import type { BlockIdString } from '../types/wire';

export interface ActiveSlashMenuState {
  readonly blockId: BlockIdString;
  readonly slashStartUtf16: number;
  readonly slashEndUtf16: number;
  readonly query: string;
  readonly anchorRect: { readonly top: number; readonly left: number; readonly bottom: number };
}

export interface ActiveMentionMenuState {
  readonly blockId: BlockIdString;
  readonly triggerStartUtf16: number;
  readonly triggerEndUtf16: number;
  readonly query: string;
  readonly anchorRect: { readonly top: number; readonly left: number; readonly bottom: number };
}

export interface ActiveBlockMenuState {
  readonly blockId: BlockIdString;
  readonly anchorRect: { readonly top: number; readonly left: number; readonly bottom: number };
}

export interface DragDropPreviewState {
  readonly draggedBlockIds: readonly BlockIdString[];
  readonly targetBlockId: BlockIdString;
  readonly placement: 'before' | 'after' | 'inside';
  readonly indicatorY: number;
  readonly indicatorLeft: number;
  readonly indicatorWidth: number;
  readonly valid: boolean;
}

type Listener = () => void;

/**
 * Isolated ephemeral UI interaction store (`Diagram 2`, `RC-16`, `RND-001`):
 * stores hover, drag indicator, and popover states strictly outside `EditorStore`
 * so hovering blocks, dragging handles, or filtering menus causes ZERO document block re-renders.
 */
export class InteractionStore {
  private hoveredBlockId: BlockIdString | null = null;
  private dragPreview: DragDropPreviewState | null = null;
  private slashMenu: ActiveSlashMenuState | null = null;
  private mentionMenu: ActiveMentionMenuState | null = null;
  private blockMenu: ActiveBlockMenuState | null = null;

  private readonly hoverListeners = new Map<BlockIdString, Set<Listener>>();
  private readonly dragListeners = new Set<Listener>();
  private readonly overlayListeners = new Set<Listener>();

  getHoveredBlockId(): BlockIdString | null {
    return this.hoveredBlockId;
  }

  setHoveredBlockId(next: BlockIdString | null): void {
    if (this.hoveredBlockId === next) return;
    const prev = this.hoveredBlockId;
    this.hoveredBlockId = next;
    if (prev) {
      const set = this.hoverListeners.get(prev);
      if (set) for (const fn of set) fn();
    }
    if (next) {
      const set = this.hoverListeners.get(next);
      if (set) for (const fn of set) fn();
    }
  }

  subscribeBlockHover(blockId: BlockIdString, listener: Listener): () => void {
    let set = this.hoverListeners.get(blockId);
    if (!set) {
      set = new Set();
      this.hoverListeners.set(blockId, set);
    }
    set.add(listener);
    return () => {
      set?.delete(listener);
      if (set?.size === 0) this.hoverListeners.delete(blockId);
    };
  }

  getDragPreview(): DragDropPreviewState | null {
    return this.dragPreview;
  }

  setDragPreview(next: DragDropPreviewState | null): void {
    if (this.dragPreview === next) return;
    this.dragPreview = next;
    for (const fn of this.dragListeners) fn();
  }

  subscribeDragPreview(listener: Listener): () => void {
    this.dragListeners.add(listener);
    return () => this.dragListeners.delete(listener);
  }

  getSlashMenu(): ActiveSlashMenuState | null {
    return this.slashMenu;
  }

  setSlashMenu(next: ActiveSlashMenuState | null): void {
    this.slashMenu = next;
    for (const fn of this.overlayListeners) fn();
  }

  getMentionMenu(): ActiveMentionMenuState | null {
    return this.mentionMenu;
  }

  setMentionMenu(next: ActiveMentionMenuState | null): void {
    this.mentionMenu = next;
    for (const fn of this.overlayListeners) fn();
  }

  getBlockMenu(): ActiveBlockMenuState | null {
    return this.blockMenu;
  }

  setBlockMenu(next: ActiveBlockMenuState | null): void {
    this.blockMenu = next;
    for (const fn of this.overlayListeners) fn();
  }

  closeAllMenus(): void {
    if (!this.slashMenu && !this.mentionMenu && !this.blockMenu) return;
    this.slashMenu = null;
    this.mentionMenu = null;
    this.blockMenu = null;
    for (const fn of this.overlayListeners) fn();
  }

  subscribeOverlays(listener: Listener): () => void {
    this.overlayListeners.add(listener);
    return () => this.overlayListeners.delete(listener);
  }
}

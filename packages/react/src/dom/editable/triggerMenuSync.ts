import type { InteractionStore } from '../../store/InteractionStore';
import type { BlockSnapshot } from '../../types/wire';

export function getCaretRectOrBlockRect(el: HTMLElement): { top: number; left: number; bottom: number } {
  if (typeof window !== 'undefined') {
    const sel = window.getSelection();
    if (sel && sel.rangeCount > 0) {
      const r = sel.getRangeAt(0).getBoundingClientRect();
      if (r.width > 0 || r.height > 0) {
        return { top: r.top, left: r.left, bottom: r.bottom };
      }
    }
  }
  const rect = el.getBoundingClientRect();
  return { top: rect.top, left: rect.left, bottom: rect.bottom };
}

export function syncTriggerMenus(
  el: HTMLElement,
  block: BlockSnapshot,
  caretUtf16: number,
  interactions: InteractionStore,
): void {
  if (block.blockType === 'core.code') {
    interactions.closeAllMenus();
    return;
  }
  const before = block.plainText.slice(0, caretUtf16);

  // 1. Slash command trigger `/` at block start or preceded by whitespace
  const slashIdx = before.lastIndexOf('/');
  if (slashIdx >= 0 && (slashIdx === 0 || /\s/.test(before[slashIdx - 1] ?? ''))) {
    const query = before.slice(slashIdx + 1);
    if (!/\s/.test(query) && query.length <= 24) {
      interactions.setMentionMenu(null);
      interactions.setSlashMenu({
        blockId: block.id,
        slashStartUtf16: slashIdx,
        slashEndUtf16: caretUtf16,
        query,
        anchorRect: getCaretRectOrBlockRect(el),
      });
      return;
    }
  }
  if (interactions.getSlashMenu()?.blockId === block.id) {
    interactions.setSlashMenu(null);
  }

  // 2. Mention trigger `@` at block start or preceded by whitespace
  const atIdx = before.lastIndexOf('@');
  if (atIdx >= 0 && (atIdx === 0 || /\s/.test(before[atIdx - 1] ?? ''))) {
    const query = before.slice(atIdx + 1);
    if (!/\s/.test(query) && query.length <= 24) {
      interactions.setMentionMenu({
        blockId: block.id,
        triggerStartUtf16: atIdx,
        triggerEndUtf16: caretUtf16,
        query,
        anchorRect: getCaretRectOrBlockRect(el),
      });
      return;
    }
  }
  if (interactions.getMentionMenu()?.blockId === block.id) {
    interactions.setMentionMenu(null);
  }
}

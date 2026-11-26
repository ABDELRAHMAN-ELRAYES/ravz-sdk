import type { NativeBridgeClient } from '../bridge/NativeBridge';
import type { EditorStore } from '../store/EditorStore';
import type { ChangeSetSnapshot, DocumentSliceWire, SliceNodeWire } from '../types/wire';
import { RavzSdkError } from '../types/wire';
import { sanitizeHtmlToSlice, serializeSliceToHtml } from './ClipboardSanitizer';

export const MAX_CLIPBOARD_PASTE_BYTES = 1024 * 1024;
export const RAVZ_CLIPBOARD_MIME = 'application/x-ravz-slice+json';

export interface ClipboardEnvelope {
  readonly plainText: string;
  readonly html: string;
  readonly ravzSliceJson: string | null;
}

function flattenSlicePlainText(nodes: SliceNodeWire[]): string {
  const parts: string[] = [];
  for (const node of nodes) {
    const line = node.content
      .map((seg) => {
        if (seg.kind === 'hard_break') return '\n';
        if (seg.kind === 'inline_node') {
          if (typeof seg.attrs.label === 'string') return seg.attrs.label;
          if (typeof seg.attrs.handle === 'string') return seg.attrs.handle;
          return `[${seg.nodeType}]`;
        }
        return seg.text;
      })
      .join('');
    parts.push(line);
    if (node.children.length > 0) {
      parts.push(flattenSlicePlainText(node.children));
    }
  }
  return parts.join('\n');
}

export class ClipboardController {
  private readonly bridge: NativeBridgeClient;
  private readonly store: EditorStore;

  constructor(bridge: NativeBridgeClient, store: EditorStore) {
    this.bridge = bridge;
    this.store = store;
  }

  copySelection(): ClipboardEnvelope {
    const slice = this.bridge.extractSlice();
    return {
      plainText: flattenSlicePlainText(slice.nodes),
      html: serializeSliceToHtml(slice),
      ravzSliceJson: JSON.stringify(slice),
    };
  }

  cutSelection(): { envelope: ClipboardEnvelope; changeSet: ChangeSetSnapshot } {
    const envelope = this.copySelection();
    const delta = this.bridge.dispatchCommand({ type: 'DeleteSelectionOrBlock' });
    this.store.applyDelta(delta);
    return { envelope, changeSet: delta.changeSet };
  }

  paste(payload: {
    plainText?: string;
    html?: string | null;
    ravzSliceJson?: string | null;
  }): ChangeSetSnapshot {
    if (payload.ravzSliceJson) {
      if (payload.ravzSliceJson.length > MAX_CLIPBOARD_PASTE_BYTES) {
        throw new RavzSdkError(
          'FFI-PAYLOAD-TOO-LARGE',
          `Clipboard slice size ${payload.ravzSliceJson.length} exceeds ${MAX_CLIPBOARD_PASTE_BYTES}`,
        );
      }
      const slice = JSON.parse(payload.ravzSliceJson) as DocumentSliceWire;
      const delta = this.bridge.dispatchIntent({ type: 'PasteSlice', slice });
      this.store.applyDelta(delta);
      return delta.changeSet;
    }

    if (payload.html) {
      if (payload.html.length > MAX_CLIPBOARD_PASTE_BYTES) {
        throw new RavzSdkError(
          'FFI-PAYLOAD-TOO-LARGE',
          `Clipboard HTML size ${payload.html.length} exceeds ${MAX_CLIPBOARD_PASTE_BYTES}`,
        );
      }
      const sanitizedSlice = sanitizeHtmlToSlice(payload.html);
      if (sanitizedSlice && sanitizedSlice.nodes.length > 0) {
        const delta = this.bridge.dispatchIntent({ type: 'PasteSlice', slice: sanitizedSlice });
        this.store.applyDelta(delta);
        return delta.changeSet;
      }
    }

    const text = payload.plainText ?? '';
    if (text.length > MAX_CLIPBOARD_PASTE_BYTES) {
      throw new RavzSdkError(
        'FFI-PAYLOAD-TOO-LARGE',
        `Clipboard text size ${text.length} exceeds ${MAX_CLIPBOARD_PASTE_BYTES}`,
      );
    }
    const delta = this.bridge.dispatchIntent({ type: 'PastePlainText', text });
    this.store.applyDelta(delta);
    return delta.changeSet;
  }
}

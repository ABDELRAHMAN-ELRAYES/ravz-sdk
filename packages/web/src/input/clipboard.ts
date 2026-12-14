/**
 * Ordered Clipboard Codec Registry & Synchronous Copy/Cut/Paste Pipeline
 * (`@ravz/web/src/input/clipboard.ts`, §7.5, ADR-W08).
 *
 * Built-in codecs:
 * 1. `ravz-slice` (`application/x-ravz-slice+json`): lossless round-trip within/between Ravz editors.
 * 2. `plain-text` (`text/plain`): engine-authoritative plain-text copy & multi-paragraph paste.
 *
 * Host and interchange codecs (`text/html` via future Rust `ravz-interchange`) plug into `ClipboardCodec[]`
 * without parsing untrusted HTML inside `@ravz/web`.
 */

import { commands, intents, type IntentPayload, type RavzCoreEditor } from '@ravz/core';
import { cloneNullProtoRecord } from '../security/url-policy';
import { htmlClipboardCodec } from './html-clipboard';

/** @public */
export const RAVZ_SLICE_MIME = 'application/x-ravz-slice+json' as const;

/** @public */
export const DEFAULT_MAX_CLIPBOARD_BYTES = 4 * 1024 * 1024; // 4 MiB ceiling (`LIM-WEB-CLIPBOARD-BYTES`)

/** @public */
export interface ExportedSelectionPayload {
  readonly isEmpty: boolean;
  readonly plainText: string;
  readonly sliceJson: string;
}

/** @public */
export type DecodedClipboardIntent =
  | { readonly kind: 'slice'; readonly sliceJson: string }
  | { readonly kind: 'plainText'; readonly text: string };

/**
 * Pluggable clipboard payload codec (`§7.5`).
 * @public
 */
export interface ClipboardCodec {
  readonly id: string;
  readonly mimeTypes: readonly string[];
  readonly encode?: ((exported: ExportedSelectionPayload) => Readonly<Record<string, string>>) | undefined;
  readonly decode?: ((payloads: Readonly<Record<string, string>>) => DecodedClipboardIntent | null) | undefined;
}

export const nativeSliceClipboardCodec: ClipboardCodec = Object.freeze<ClipboardCodec>({
  id: 'ravz.native-slice',
  mimeTypes: [RAVZ_SLICE_MIME],
  encode(exported: ExportedSelectionPayload): Readonly<Record<string, string>> {
    if (exported.isEmpty || !exported.sliceJson) return {};
    return { [RAVZ_SLICE_MIME]: exported.sliceJson };
  },
  decode(payloads: Readonly<Record<string, string>>): DecodedClipboardIntent | null {
    const raw = payloads[RAVZ_SLICE_MIME];
    if (typeof raw === 'string' && raw.trim().length > 0) {
      return { kind: 'slice', sliceJson: raw };
    }
    return null;
  },
});

export const plainTextClipboardCodec: ClipboardCodec = Object.freeze<ClipboardCodec>({
  id: 'ravz.plain-text',
  mimeTypes: ['text/plain'],
  encode(exported: ExportedSelectionPayload): Readonly<Record<string, string>> {
    if (exported.isEmpty && exported.plainText.length === 0) return {};
    return { 'text/plain': exported.plainText };
  },
  decode(payloads: Readonly<Record<string, string>>): DecodedClipboardIntent | null {
    const raw = payloads['text/plain'];
    if (typeof raw === 'string' && raw.length > 0) {
      return { kind: 'plainText', text: raw.replace(/\r\n/g, '\n').replace(/\r/g, '\n') };
    }
    return null;
  },
});

export class ClipboardCodecRegistry {
  private readonly codecs: readonly ClipboardCodec[];
  private readonly maxBytes: number;

  public constructor(customCodecs?: readonly ClipboardCodec[], maxBytes = DEFAULT_MAX_CLIPBOARD_BYTES) {
    // Custom codecs precede plain-text fallback, while native Ravz slice stays highest priority unless overridden
    this.codecs = Object.freeze([
      nativeSliceClipboardCodec,
      ...(customCodecs ?? []),
      htmlClipboardCodec,
      plainTextClipboardCodec,
    ]);
    this.maxBytes = maxBytes;
  }

  public writeToDataTransfer(
    dt: DataTransfer,
    exported: ExportedSelectionPayload,
    onDiagnostic?: (code: string, detail: string) => void,
  ): boolean {
    if (exported.isEmpty) return false;
    let wroteAny = false;
    for (const codec of this.codecs) {
      if (!codec.encode) continue;
      try {
        const out = codec.encode(exported);
        for (const [mime, val] of Object.entries(out)) {
          if (val.length * 2 > this.maxBytes) {
            onDiagnostic?.('LIM-WEB-CLIPBOARD-BYTES', `Clipboard write exceeded ${this.maxBytes} bytes for ${mime}`);
            continue;
          }
          dt.setData(mime, val);
          wroteAny = true;
        }
      } catch {
        onDiagnostic?.('WEB-015', `Clipboard codec '${codec.id}' threw during encode`);
      }
    }
    return wroteAny;
  }

  public decodeFromDataTransfer(
    dt: DataTransfer,
    onDiagnostic?: (code: string, detail: string) => void,
  ): IntentPayload | null {
    const collected: Record<string, string> = cloneNullProtoRecord({});
    const wantedMimes = new Set<string>();
    for (const c of this.codecs) {
      for (const m of c.mimeTypes) wantedMimes.add(m);
    }

    let totalBytes = 0;
    for (const mime of wantedMimes) {
      const val = dt.getData(mime);
      if (val) {
        totalBytes += val.length * 2;
        if (totalBytes > this.maxBytes) {
          onDiagnostic?.('LIM-WEB-CLIPBOARD-BYTES', `Clipboard payload (${totalBytes} B) exceeded ${this.maxBytes} B`);
          onDiagnostic?.('WEB-015', 'Clipboard payload rejected due to byte limit');
          return null;
        }
        if (val.includes('\0')) {
          onDiagnostic?.('WEB-015', `Clipboard payload for ${mime} rejected due to NUL byte`);
          return null;
        }
        collected[mime] = val;
      }
    }

    for (const codec of this.codecs) {
      if (!codec.decode) continue;
      try {
        const res = codec.decode(collected);
        if (res) {
          return res.kind === 'slice'
            ? intents.pasteSlice(res.sliceJson)
            : intents.pastePlainText(res.text);
        }
      } catch {
        onDiagnostic?.('WEB-015', `Clipboard codec '${codec.id}' threw during decode`);
      }
    }
    return null;
  }
}

export function handleClipboardCopyOrCut(
  ev: ClipboardEvent,
  isCut: boolean,
  editor: RavzCoreEditor,
  registry: ClipboardCodecRegistry,
  readOnly: boolean,
  onDiagnostic?: (code: string, detail: string) => void,
): void {
  const dt = ev.clipboardData;
  if (!dt) return;
  const exported = editor.exportSelection();
  if (exported.isEmpty) return;

  ev.preventDefault();
  registry.writeToDataTransfer(dt, exported, onDiagnostic);

  if (isCut && !readOnly) {
    // Cut executes as one atomic transaction (`§7.5`)
    editor.dispatch(commands.deleteBackward());
  }
}

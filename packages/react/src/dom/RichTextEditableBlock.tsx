import { memo, useCallback, useLayoutEffect, useRef, useState } from 'react';
import type { CSSProperties, ClipboardEvent, CompositionEvent, FormEvent, KeyboardEvent } from 'react';
import { computeWritingDirection } from '../adapter/SelectionCoordinator';
import { computeMinimalUtf16Diff } from '../adapter/utf16Diff';
import type { ClipboardController } from '../adapter/ClipboardController';
import type { KeymapResolver } from '../public/keymap';
import type { RavzEditor } from '../public/createEditor';
import { BlockErrorBoundary } from '../render/BlockErrorBoundary';
import type { InlineRendererRegistry } from '../render/BlockRendererRegistry';
import type { InteractionStore } from '../store/InteractionStore';
import { useEditorTheme } from '../theme/ThemeContext';
import type { BlockSnapshot, InlineRunSnapshot } from '../types/wire';
import {
  computeUtf16OffsetFromDomPoint,
  extractCanonicalPlainTextFromDom,
  findEditableBlockRoot,
  resolveDomPointFromUtf16,
} from './DomSelectionMapper';
import { isSafeHref as isLinkAllowed } from '../utils/url';
import { buildInlineRunCss } from './editable/inlineRunStyles';
import { getCaretRectOrBlockRect, syncTriggerMenus } from './editable/triggerMenuSync';
import { matchMarkdownBlockPrefix } from './markdownShortcuts';

export interface RichTextEditableBlockProps {
  readonly block: BlockSnapshot;
  readonly editor: RavzEditor;
  readonly clipboard: ClipboardController;
  readonly interactions: InteractionStore;
  readonly keymapResolver: KeymapResolver;
  readonly inlineRenderers?: InlineRendererRegistry | undefined;
  readonly readOnly: boolean;
  readonly isFocusBlock: boolean;
  readonly placeholder?: string | undefined;
  readonly role?: string | undefined;
  readonly ariaLevel?: number | undefined;
  readonly style?: CSSProperties | undefined;
  readonly onLinkPress?: ((href: string) => void) | undefined;
  readonly onNavigateAdjacentBlock?: ((blockId: string, direction: 'prev' | 'next') => boolean) | undefined;
}

/**
 * Unified single-pipeline DOM rich-text block (`RC-01`, `RC-05`, `INP-002`):
 * renders formatted runs, colors, links, and inline pills directly inside `contenteditable`
 * with zero Preview/Edit component swap and bijective UTF-16 selection mapping.
 */
export const RichTextEditableBlock = memo(function RichTextEditableBlock(
  props: RichTextEditableBlockProps,
) {
  const {
    block,
    editor,
    clipboard,
    interactions,
    keymapResolver,
    inlineRenderers,
    readOnly,
    isFocusBlock,
    placeholder,
    role = 'textbox',
    ariaLevel,
    style,
    onLinkPress,
    onNavigateAdjacentBlock,
  } = props;

  const theme = useEditorTheme();
  const rootRef = useRef<HTMLDivElement | null>(null);
  const isComposingRef = useRef(false);
  const [domEpoch, setDomEpoch] = useState(0);

  const dir = computeWritingDirection(block.plainText);
  const effectiveDir = dir === 'auto' ? 'auto' : dir;

  const syncDomSelectionToEngine = useCallback((): { startUtf16: number; endUtf16: number } | null => {
    const el = rootRef.current;
    if (!el || typeof window === 'undefined') return null;
    const winSel = window.getSelection();
    if (!winSel || winSel.rangeCount === 0 || !winSel.anchorNode || !winSel.focusNode) return null;

    const anchorRoot = findEditableBlockRoot(winSel.anchorNode);
    const focusRoot = findEditableBlockRoot(winSel.focusNode);
    if (!anchorRoot || !focusRoot) return null;

    const aOff = computeUtf16OffsetFromDomPoint(
      anchorRoot.rootEl,
      winSel.anchorNode,
      winSel.anchorOffset,
    );
    const fOff = computeUtf16OffsetFromDomPoint(
      focusRoot.rootEl,
      winSel.focusNode,
      winSel.focusOffset,
    );

    if (anchorRoot.blockId === focusRoot.blockId && aOff === fOff) {
      const cur = editor.getSelection();
      if (
        cur.kind !== 'collapsed' ||
        cur.blockId !== anchorRoot.blockId ||
        cur.offsetUtf16 !== aOff
      ) {
        editor.setSelection({
          kind: 'collapsed',
          blockId: anchorRoot.blockId,
          offsetUtf16: aOff,
        });
      }
      return anchorRoot.blockId === block.id ? { startUtf16: aOff, endUtf16: aOff } : null;
    }

    editor.setSelection({
      kind: 'textRange',
      anchor: { blockId: anchorRoot.blockId, offsetUtf16: aOff },
      focus: { blockId: focusRoot.blockId, offsetUtf16: fOff },
    });
    if (anchorRoot.blockId === block.id && focusRoot.blockId === block.id) {
      return { startUtf16: Math.min(aOff, fOff), endUtf16: Math.max(aOff, fOff) };
    }
    return null;
  }, [block.id, editor]);

  // Restore DOM selection synchronously after React commits updated runs (`RC-05`)
  useLayoutEffect(() => {
    if (readOnly || isComposingRef.current || !isFocusBlock) return;
    const el = rootRef.current;
    if (!el || typeof window === 'undefined') return;
    const sel = editor.getSelection();
    const winSel = window.getSelection();
    if (!winSel) return;

    if (sel.kind === 'collapsed' && sel.blockId === block.id) {
      const pt = resolveDomPointFromUtf16(el, sel.offsetUtf16);
      if (document.activeElement !== el) {
        el.focus({ preventScroll: true });
      }
      if (
        winSel.rangeCount !== 1 ||
        !winSel.isCollapsed ||
        winSel.anchorNode !== pt.node ||
        winSel.anchorOffset !== pt.offset
      ) {
        winSel.setBaseAndExtent(pt.node, pt.offset, pt.node, pt.offset);
      }
      syncTriggerMenus(el, block, sel.offsetUtf16, interactions);
    } else if (
      sel.kind === 'textRange' &&
      sel.anchor.blockId === block.id &&
      sel.focus.blockId === block.id
    ) {
      const aPt = resolveDomPointFromUtf16(el, sel.anchor.offsetUtf16);
      const fPt = resolveDomPointFromUtf16(el, sel.focus.offsetUtf16);
      if (document.activeElement !== el) {
        el.focus({ preventScroll: true });
      }
      if (
        winSel.rangeCount !== 1 ||
        winSel.anchorNode !== aPt.node ||
        winSel.anchorOffset !== aPt.offset ||
        winSel.focusNode !== fPt.node ||
        winSel.focusOffset !== fPt.offset
      ) {
        winSel.setBaseAndExtent(aPt.node, aPt.offset, fPt.node, fPt.offset);
      }
    }
  }, [block, domEpoch, editor, interactions, isFocusBlock, readOnly]);

  // Attach native `beforeinput` listener so text/format mutations go straight through Rust core
  useLayoutEffect(() => {
    const el = rootRef.current;
    if (!el || readOnly) return;

    const onBeforeInput = (ev: InputEvent) => {
      if (isComposingRef.current || ev.isComposing) return;

      const inputType = ev.inputType;
      if (inputType === 'insertText' && typeof ev.data === 'string') {
        ev.preventDefault();
        const coords = syncDomSelectionToEngine();
        const caret = coords ? coords.endUtf16 : block.utf16Len;

        // Check Notion-style Markdown prefix autoformatting on `core.paragraph`
        if (
          block.blockType === 'core.paragraph' &&
          coords &&
          coords.startUtf16 === coords.endUtf16 &&
          coords.startUtf16 <= 4
        ) {
          const prefix = block.plainText.slice(0, coords.startUtf16);
          const md = matchMarkdownBlockPrefix(prefix, ev.data);
          if (md) {
            editor.dispatchCommand({
              type: 'ExecuteSlashCommand',
              blockId: block.id,
              slashStartUtf16: 0,
              slashEndUtf16: md.prefixLengthUtf16,
              blockType: md.targetBlockType,
              ...(md.properties ? { properties: md.properties } : {}),
            });
            if (md.insertParagraphAfterDivider) {
              editor.dispatchCommand({
                type: 'InsertBlockAfter',
                targetBlockId: block.id,
                blockType: 'core.paragraph',
              });
            }
            return;
          }
        }

        editor.dispatchIntent({ type: 'InsertText', text: ev.data });
        const updated = editor.getBlock(block.id);
        if (updated) {
          syncTriggerMenus(el, updated, caret + ev.data.length, interactions);
        }
        return;
      }

      if (inputType === 'insertParagraph') {
        ev.preventDefault();
        syncDomSelectionToEngine();
        if (block.blockType === 'core.code') {
          editor.dispatchIntent({ type: 'InsertText', text: '\n' });
        } else {
          editor.dispatchIntent({ type: 'InsertParagraph' });
        }
        return;
      }

      if (inputType === 'insertLineBreak') {
        ev.preventDefault();
        syncDomSelectionToEngine();
        editor.dispatchIntent({ type: 'InsertHardBreak' });
        return;
      }

      if (
        inputType === 'deleteContentBackward' ||
        inputType === 'deleteWordBackward' ||
        inputType === 'deleteSoftLineBackward'
      ) {
        ev.preventDefault();
        syncDomSelectionToEngine();
        const unit =
          inputType === 'deleteWordBackward'
            ? 'word'
            : inputType === 'deleteSoftLineBackward'
              ? 'line'
              : 'grapheme';
        editor.dispatchIntent({ type: 'DeleteBackward', unit });
        return;
      }

      if (inputType === 'deleteContentForward' || inputType === 'deleteWordForward') {
        ev.preventDefault();
        syncDomSelectionToEngine();
        const unit = inputType === 'deleteWordForward' ? 'word' : 'grapheme';
        editor.dispatchIntent({ type: 'DeleteForward', unit });
        return;
      }

      if (inputType === 'formatBold') {
        ev.preventDefault();
        syncDomSelectionToEngine();
        editor.dispatchCommand({ type: 'ToggleMark', mark: 'bold' });
        return;
      }
      if (inputType === 'formatItalic') {
        ev.preventDefault();
        syncDomSelectionToEngine();
        editor.dispatchCommand({ type: 'ToggleMark', mark: 'italic' });
        return;
      }
      if (inputType === 'formatUnderline') {
        ev.preventDefault();
        syncDomSelectionToEngine();
        editor.dispatchCommand({ type: 'ToggleMark', mark: 'underline' });
        return;
      }
      if (inputType === 'formatStrikeThrough') {
        ev.preventDefault();
        syncDomSelectionToEngine();
        editor.dispatchCommand({ type: 'ToggleMark', mark: 'strikethrough' });
        return;
      }
      if (inputType === 'historyUndo') {
        ev.preventDefault();
        editor.undo();
        return;
      }
      if (inputType === 'historyRedo') {
        ev.preventDefault();
        editor.redo();
      }
    };

    el.addEventListener('beforeinput', onBeforeInput);
    return () => el.removeEventListener('beforeinput', onBeforeInput);
  }, [block, editor, interactions, readOnly, syncDomSelectionToEngine]);

  const handleFallbackInput = useCallback(
    (ev: FormEvent<HTMLDivElement>) => {
      if (readOnly || isComposingRef.current) return;
      const el = ev.currentTarget;
      const domPlain = extractCanonicalPlainTextFromDom(el);
      if (domPlain === block.plainText) return;
      const diff = computeMinimalUtf16Diff(block.plainText, domPlain);
      setDomEpoch((n) => n + 1);
      editor.dispatchIntent({
        type: 'ReplaceRange',
        blockId: block.id,
        startUtf16: diff.startUtf16,
        endUtf16: diff.endUtf16,
        text: diff.insertText,
      });
      const updated = editor.getBlock(block.id);
      if (updated) {
        const nextCaret = diff.startUtf16 + diff.insertText.length;
        syncTriggerMenus(el, updated, nextCaret, interactions);
      }
    },
    [block.id, block.plainText, editor, interactions, readOnly],
  );

  const handleCompositionStart = useCallback(
    (_ev: CompositionEvent<HTMLDivElement>) => {
      if (readOnly) return;
      isComposingRef.current = true;
      const sel = editor.getSelection();
      const offsetUtf16 =
        sel.kind === 'collapsed' && sel.blockId === block.id ? sel.offsetUtf16 : block.utf16Len;
      editor.dispatchIntent({
        type: 'StartComposition',
        blockId: block.id,
        offsetUtf16,
      });
    },
    [block.id, block.utf16Len, editor, readOnly],
  );

  const handleCompositionUpdate = useCallback(
    (ev: CompositionEvent<HTMLDivElement>) => {
      if (readOnly || !isComposingRef.current) return;
      const data = ev.data ?? '';
      editor.dispatchIntent({
        type: 'UpdateComposition',
        text: data,
        selectionUtf16: data.length,
      });
    },
    [editor, readOnly],
  );

  const handleCompositionEnd = useCallback(
    (ev: CompositionEvent<HTMLDivElement>) => {
      if (readOnly || !isComposingRef.current) return;
      isComposingRef.current = false;
      const finalText = ev.data ?? '';
      setDomEpoch((n) => n + 1);
      editor.dispatchIntent({
        type: 'CommitComposition',
        finalText,
      });
    },
    [editor, readOnly],
  );

  const handleKeyDown = useCallback(
    (ev: KeyboardEvent<HTMLDivElement>) => {
      if (readOnly || isComposingRef.current || ev.nativeEvent.isComposing) return;

      // Let open Slash or Mention menus handle navigation keys first via window listener if active
      if (interactions.getSlashMenu() || interactions.getMentionMenu()) {
        if (
          ev.key === 'ArrowDown' ||
          ev.key === 'ArrowUp' ||
          ev.key === 'Enter' ||
          ev.key === 'Tab' ||
          ev.key === 'Escape'
        ) {
          return;
        }
      }

      if (ev.key === 'Escape') {
        ev.preventDefault();
        interactions.closeAllMenus();
        editor.setSelection({ kind: 'block', blockIds: [block.id] });
        rootRef.current?.blur();
        return;
      }

      const mod = ev.metaKey || ev.ctrlKey;
      if (mod && (ev.key === 'z' || ev.key === 'Z')) {
        ev.preventDefault();
        if (ev.shiftKey) editor.redo();
        else editor.undo();
        return;
      }
      if (mod && (ev.key === 'y' || ev.key === 'Y')) {
        ev.preventDefault();
        editor.redo();
        return;
      }

      const mapped = keymapResolver.resolve({
        key: ev.key,
        metaKey: ev.metaKey,
        ctrlKey: ev.ctrlKey,
        shiftKey: ev.shiftKey,
        altKey: ev.altKey,
      });
      if (mapped) {
        ev.preventDefault();
        syncDomSelectionToEngine();
        editor.dispatchCommand(mapped);
        return;
      }

      if (ev.key === 'Tab') {
        ev.preventDefault();
        syncDomSelectionToEngine();
        if (block.blockType === 'core.code' && !ev.shiftKey) {
          editor.dispatchIntent({ type: 'InsertText', text: '  ' });
        } else {
          editor.dispatchCommand({
            type: ev.shiftKey ? 'OutdentBlock' : 'IndentBlock',
            blockId: block.id,
          });
        }
        return;
      }

      if (ev.key === 'Enter') {
        ev.preventDefault();
        syncDomSelectionToEngine();
        if (ev.shiftKey) {
          editor.dispatchIntent({ type: 'InsertHardBreak' });
        } else if (block.blockType === 'core.code') {
          editor.dispatchIntent({ type: 'InsertText', text: '\n' });
        } else {
          editor.dispatchIntent({ type: 'InsertParagraph' });
        }
        return;
      }

      if (ev.key === 'Backspace' && !mod && !ev.altKey) {
        ev.preventDefault();
        syncDomSelectionToEngine();
        editor.dispatchIntent({ type: 'DeleteBackward', unit: 'grapheme' });
        return;
      }

      if (ev.key === 'Delete' && !mod && !ev.altKey) {
        ev.preventDefault();
        syncDomSelectionToEngine();
        editor.dispatchIntent({ type: 'DeleteForward', unit: 'grapheme' });
        return;
      }

      if ((ev.key === 'ArrowUp' || ev.key === 'ArrowDown') && !ev.shiftKey && onNavigateAdjacentBlock) {
        const coords = syncDomSelectionToEngine();
        if (coords && coords.startUtf16 === coords.endUtf16) {
          if (ev.key === 'ArrowUp' && coords.startUtf16 === 0) {
            if (onNavigateAdjacentBlock(block.id, 'prev')) {
              ev.preventDefault();
            }
          } else if (ev.key === 'ArrowDown' && coords.endUtf16 === block.utf16Len) {
            if (onNavigateAdjacentBlock(block.id, 'next')) {
              ev.preventDefault();
            }
          }
        }
      }
    },
    [
      block.blockType,
      block.id,
      block.utf16Len,
      editor,
      interactions,
      keymapResolver,
      onNavigateAdjacentBlock,
      readOnly,
      syncDomSelectionToEngine,
    ],
  );

  const handleCopy = useCallback(
    (ev: ClipboardEvent<HTMLDivElement>) => {
      syncDomSelectionToEngine();
      const payload = clipboard.copySelection();
      ev.clipboardData.setData('text/plain', payload.plainText);
      if (payload.html) {
        ev.clipboardData.setData('text/html', payload.html);
      }
      if (payload.ravzSliceJson) {
        ev.clipboardData.setData('application/x-ravz-slice+json', payload.ravzSliceJson);
      }
      ev.preventDefault();
    },
    [clipboard, syncDomSelectionToEngine],
  );

  const handleCut = useCallback(
    (ev: ClipboardEvent<HTMLDivElement>) => {
      if (readOnly) return;
      syncDomSelectionToEngine();
      const { envelope } = clipboard.cutSelection();
      ev.clipboardData.setData('text/plain', envelope.plainText);
      if (envelope.html) {
        ev.clipboardData.setData('text/html', envelope.html);
      }
      if (envelope.ravzSliceJson) {
        ev.clipboardData.setData('application/x-ravz-slice+json', envelope.ravzSliceJson);
      }
      ev.preventDefault();
    },
    [clipboard, readOnly, syncDomSelectionToEngine],
  );

  const handlePaste = useCallback(
    (ev: ClipboardEvent<HTMLDivElement>) => {
      if (readOnly) return;
      syncDomSelectionToEngine();
      const ravzSliceJson = ev.clipboardData.getData('application/x-ravz-slice+json') || null;
      const html = ev.clipboardData.getData('text/html') || null;
      const plainText = ev.clipboardData.getData('text/plain') || '';
      ev.preventDefault();
      clipboard.paste({ plainText, html, ravzSliceJson });
    },
    [clipboard, readOnly, syncDomSelectionToEngine],
  );

  const isEmpty = block.runs.length === 0;
  const lastRun = block.runs[block.runs.length - 1];
  const needsTrailingBr =
    isEmpty ||
    lastRun?.kind === 'hard_break' ||
    (lastRun?.kind === 'text' && lastRun.text.endsWith('\n'));

  return (
    <div style={{ position: 'relative', width: '100%' }}>
      {!readOnly && isEmpty && placeholder ? (
        <span
          aria-hidden="true"
          style={{
            position: 'absolute',
            insetInlineStart: 0,
            top: 0,
            color: theme.colors.textMuted,
            pointerEvents: 'none',
            userSelect: 'none',
            fontFamily: style?.fontFamily ?? theme.typography.bodyFontFamily,
            fontSize: style?.fontSize ?? theme.typography.bodySize,
            lineHeight: style?.lineHeight ?? `${theme.typography.bodyLineHeight}px`,
            fontWeight: style?.fontWeight ?? 400,
            opacity: 0.65,
          }}
        >
          {placeholder}
        </span>
      ) : null}
      <div
        key={`${block.id}-${domEpoch}`}
        ref={rootRef}
        role={role}
        aria-level={ariaLevel}
        aria-multiline={true}
        aria-readonly={readOnly}
        contentEditable={!readOnly}
        suppressContentEditableWarning
        spellCheck={!readOnly && block.blockType !== 'core.code'}
        dir={effectiveDir}
        data-ravz-editable={block.id}
        data-ravz-block-type={block.blockType}
        onFocus={() => {
          const cur = editor.getSelection();
          if (
            (cur.kind === 'collapsed' && cur.blockId === block.id) ||
            (cur.kind === 'textRange' &&
              (cur.anchor.blockId === block.id || cur.focus.blockId === block.id))
          ) {
            return;
          }
          syncDomSelectionToEngine();
        }}
        onMouseUp={() => {
          if (!readOnly) syncDomSelectionToEngine();
        }}
        onKeyUp={(ev) => {
          if (
            !readOnly &&
            (ev.key === 'ArrowLeft' ||
              ev.key === 'ArrowRight' ||
              ev.key === 'ArrowUp' ||
              ev.key === 'ArrowDown' ||
              ev.key === 'Home' ||
              ev.key === 'End')
          ) {
            const coords = syncDomSelectionToEngine();
            if (coords && coords.startUtf16 === coords.endUtf16 && rootRef.current) {
              syncTriggerMenus(rootRef.current, block, coords.endUtf16, interactions);
            }
          }
        }}
        onInput={handleFallbackInput}
        onCompositionStart={handleCompositionStart}
        onCompositionUpdate={handleCompositionUpdate}
        onCompositionEnd={handleCompositionEnd}
        onKeyDown={handleKeyDown}
        onCopy={handleCopy}
        onCut={handleCut}
        onPaste={handlePaste}
        style={{
          outline: 'none',
          minHeight: style?.lineHeight ?? `${theme.typography.bodyLineHeight}px`,
          color: theme.colors.textPrimary,
          fontFamily: theme.typography.bodyFontFamily,
          fontSize: theme.typography.bodySize,
          lineHeight: `${theme.typography.bodyLineHeight}px`,
          whiteSpace: 'pre-wrap',
          wordBreak: 'break-word',
          cursor: readOnly ? 'default' : 'text',
          ...style,
        }}
      >
        {block.runs.map((run: InlineRunSnapshot, idx: number) => {
          if (run.kind === 'hard_break') {
            return (
              <br
                key={`${block.id}-br-${idx}`}
                data-ravz-break="true"
                data-start-utf16={run.startUtf16}
                data-end-utf16={run.endUtf16}
              />
            );
          }

          if (run.kind === 'inline_node') {
            const nodeType = run.nodeType ?? 'unknown';
            const attrs = run.attrs ?? {};
            const InlineComp = inlineRenderers?.resolve(nodeType) ?? null;
            const mentionText =
              nodeType === 'inline.mention'
                ? `@${typeof attrs.label === 'string' && attrs.label.length > 0 ? attrs.label : typeof attrs.id === 'string' ? attrs.id : 'mention'}`
                : null;
            const defaultPill = (
              <span
                style={{
                  display: 'inline-flex',
                  alignItems: 'center',
                  padding: '0px 6px',
                  margin: '0 1px',
                  borderRadius: 4,
                  backgroundColor:
                    theme.mode === 'dark' ? 'rgba(96, 165, 250, 0.18)' : 'rgba(37, 99, 235, 0.10)',
                  color: theme.colors.accent,
                  fontWeight: 500,
                  fontSize: '0.92em',
                  lineHeight: 1.35,
                }}
              >
                {mentionText ?? `@${nodeType}`}
              </span>
            );

            return (
              <span
                key={`${block.id}-inl-${idx}`}
                contentEditable={false}
                data-ravz-inline="true"
                data-ravz-inline-kind={nodeType}
                data-start-utf16={run.startUtf16}
                data-end-utf16={run.endUtf16}
                style={{
                  display: 'inline-flex',
                  verticalAlign: 'baseline',
                  userSelect: 'all',
                }}
              >
                {InlineComp ? (
                  <BlockErrorBoundary
                    blockId={block.id}
                    blockType={nodeType}
                    fallback={defaultPill}
                  >
                    <InlineComp
                      kind={nodeType}
                      attrs={attrs}
                      marks={run.marks}
                      readOnly={readOnly}
                      theme={theme}
                      onLinkPress={onLinkPress}
                    />
                  </BlockErrorBoundary>
                ) : (
                  defaultPill
                )}
              </span>
            );
          }

          const runCss = buildInlineRunCss(run.marks, theme);
          const linkMark = run.marks.find((m) => m.type === 'link');
          const safeHref =
            linkMark && linkMark.type === 'link' && isLinkAllowed(linkMark.href)
              ? linkMark.href
              : undefined;

          if (safeHref) {
            return (
              <a
                key={`${block.id}-tx-${idx}`}
                href={safeHref}
                title={linkMark && linkMark.type === 'link' ? linkMark.title ?? safeHref : safeHref}
                data-ravz-run={idx}
                data-start-utf16={run.startUtf16}
                data-end-utf16={run.endUtf16}
                onClick={(ev) => {
                  if (readOnly || ev.metaKey || ev.ctrlKey) {
                    ev.preventDefault();
                    if (onLinkPress) onLinkPress(safeHref);
                    else if (typeof window !== 'undefined') {
                      window.open(safeHref, '_blank', 'noopener,noreferrer');
                    }
                  }
                }}
                style={runCss}
              >
                {run.text}
              </a>
            );
          }

          return (
            <span
              key={`${block.id}-tx-${idx}`}
              data-ravz-run={idx}
              data-start-utf16={run.startUtf16}
              data-end-utf16={run.endUtf16}
              style={runCss}
            >
              {run.text}
            </span>
          );
        })}
        {needsTrailingBr ? <br data-ravz-trailing-br="true" /> : null}
      </div>
    </div>
  );
});

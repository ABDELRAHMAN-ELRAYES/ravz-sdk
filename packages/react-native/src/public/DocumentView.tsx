import { memo, useEffect, useRef } from 'react';
import type { BlockRendererRegistry, InlineRendererRegistry } from '../render/BlockRendererRegistry';
import type { EditorTheme } from '../theme/tokens';
import { createEditor } from './createEditor';
import { EditorSurface } from './EditorSurface';
import type { EditorExtensionsInput } from './extensions';

/** Props accepted by {@link DocumentView}. */
export interface DocumentViewProps {
  /** Canonical v1 serialized JSON document string to render read-only. */
  readonly documentJson: string;
  /** Declarative extensions (blocks, inline nodes, commands) shared with the unified editor (`RC-02`). */
  readonly extensions?: EditorExtensionsInput | undefined;
  /** Light, dark, or custom theme produced by `createTheme()`. */
  readonly theme?: EditorTheme | undefined;
  /** Custom block renderer registry for extension blocks. */
  readonly renderers?: BlockRendererRegistry | undefined;
  /** Custom inline renderer registry for extension inline nodes. */
  readonly inlineRenderers?: InlineRendererRegistry | undefined;
  /** Reject unknown non-`core.*` block types instead of rendering inert fallbacks when `true`. */
  readonly strictSchema?: boolean | undefined;
  /** Callback invoked when tapping an allowlisted inline link. */
  readonly onLinkPress?: ((href: string) => void) | undefined;
}

/**
 * Read-only document presentation built on the exact same unified engine, extension pipeline,
 * and renderer registry as {@link EditorSurface} (`EditorMode::ReadOnly`, `§2.3`, `RC-02`).
 */
export const DocumentView = memo(function DocumentView(props: DocumentViewProps) {
  const editorRef = useRef<ReturnType<typeof createEditor> | null>(null);
  if (!editorRef.current || editorRef.current.isDestroyed()) {
    editorRef.current = createEditor({
      mode: 'readOnly',
      extensions: props.extensions,
      blockRenderers: props.renderers,
      inlineRenderers: props.inlineRenderers,
      strictSchema: props.strictSchema,
      initialDocumentJson: props.documentJson,
    });
  }

  useEffect(() => {
    editorRef.current?.loadSerialized(props.documentJson);
  }, [props.documentJson]);

  useEffect(() => {
    return () => {
      editorRef.current?.destroy();
      editorRef.current = null;
    };
  }, []);

  return (
    <EditorSurface
      editor={editorRef.current}
      readOnly
      theme={props.theme}
      renderers={props.renderers}
      inlineRenderers={props.inlineRenderers}
      onLinkPress={props.onLinkPress}
    />
  );
});

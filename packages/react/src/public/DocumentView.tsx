import { memo, useEffect } from 'react';
import type { BlockRendererRegistry, InlineRendererRegistry } from '../render/BlockRendererRegistry';
import { lightTheme } from '../theme/lightTheme';
import type { EditorTheme } from '../theme/tokens';
import { useEditor } from './useEditor';
import type { EditorExtensionsInput } from './extensions';
import { EditorSurface } from './EditorSurface';

export interface DocumentViewProps {
  readonly documentJson: string;
  readonly theme?: EditorTheme | undefined;
  readonly extensions?: EditorExtensionsInput | undefined;
  readonly renderers?: BlockRendererRegistry | undefined;
  readonly inlineRenderers?: InlineRendererRegistry | undefined;
  readonly strictSchema?: boolean | undefined;
  readonly showDocumentTitle?: boolean | undefined;
  readonly onLinkPress?: ((href: string) => void) | undefined;
  readonly onBlockRenderError?: ((blockId: string, error: Error) => void) | undefined;
}

/**
 * Unified read-only presenter (`RC-02`, `§2.3`, `§8.3`):
 * shares the exact same Rust core, extension registry, and DOM rendering pipeline
 * as `<EditorSurface />` with `readOnly={true}` — never a disconnected preview engine.
 */
export const DocumentView = memo(function DocumentView(props: DocumentViewProps) {
  const {
    documentJson,
    theme = lightTheme,
    extensions,
    renderers,
    inlineRenderers,
    strictSchema,
    showDocumentTitle,
    onLinkPress,
    onBlockRenderError,
  } = props;

  const editor = useEditor(
    {
      readOnly: true,
      initialDocumentJson: documentJson,
      extensions,
      blockRenderers: renderers,
      inlineRenderers,
      strictSchema,
    },
    [],
  );

  useEffect(() => {
    if (editor && !editor.isDestroyed()) {
      editor.loadSerialized(documentJson);
    }
  }, [documentJson, editor]);

  if (!editor) return null;

  return (
    <EditorSurface
      editor={editor}
      readOnly={true}
      showDocumentTitle={showDocumentTitle}
      theme={theme}
      renderers={renderers}
      inlineRenderers={inlineRenderers}
      onLinkPress={onLinkPress}
      onBlockRenderError={onBlockRenderError}
    />
  );
});

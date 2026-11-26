import { useEffect, useRef } from 'react';
import type { DocumentChangeEvent, EditorTransactionEvent } from '../types/wire';
import type { CreateEditorOptions, RavzEditor } from './createEditor';
import { createEditor } from './createEditor';

/**
 * React lifecycle hook creating and deterministically cleaning up a {@link RavzEditor} instance (`§8.1`).
 * Keeps `onTransaction` and `onDocumentChange` callbacks fresh across renders without recreating the engine.
 */
export function useEditor(options: CreateEditorOptions = {}): RavzEditor {
  const txRef = useRef<((ev: EditorTransactionEvent) => void) | undefined>(options.onTransaction);
  const docRef = useRef<((ev: DocumentChangeEvent) => void) | undefined>(options.onDocumentChange);
  txRef.current = options.onTransaction;
  docRef.current = options.onDocumentChange;

  const editorRef = useRef<RavzEditor | null>(null);
  if (!editorRef.current || editorRef.current.isDestroyed()) {
    editorRef.current = createEditor({
      ...options,
      onTransaction: (ev) => txRef.current?.(ev),
      onDocumentChange: (ev) => docRef.current?.(ev),
    });
  }

  useEffect(() => {
    if (options.readOnly !== undefined && editorRef.current && !editorRef.current.isDestroyed()) {
      editorRef.current.setReadOnly(options.readOnly);
    }
  }, [options.readOnly]);

  useEffect(() => {
    return () => {
      editorRef.current?.destroy();
      editorRef.current = null;
    };
  }, []);

  return editorRef.current;
}

import { useCallback, useEffect, useState } from 'react';
import { EditorSurface, initRavzWasm, useEditor } from '@ravz/react';
import { ExportJsonModal } from '../components/web/ExportJsonModal';
import { WebEditorHeader } from '../components/web/WebEditorHeader';
import { buildRichShowcaseDocumentJson, buildScaleBenchmarkDocumentJson } from '../data';
import {
  tallyWebDarkTheme,
  tallyWebExtensionsConfig,
  tallyWebLightTheme,
  tallyWebSlashItems,
  tallyWebToolbarItems,
  tallyWebUserKeymap,
} from '../extensions/web';
import { hostDb } from '../persistence';

export default function WebApp() {
  const [dark, setDark] = useState(false);
  const [locked, setLocked] = useState(false);
  const [revision, setRevision] = useState(0);
  const [docChangesCount, setDocChangesCount] = useState(0);
  const [saveStatus, setSaveStatus] = useState<string>('Synced');
  const [exportedModalJson, setExportedModalJson] = useState<string | null>(null);
  const [wasmError, setWasmError] = useState<string | null>(null);

  useEffect(() => {
    void initRavzWasm('/ravz_ffi.wasm').catch((err: unknown) => {
      setWasmError(err instanceof Error ? err.message : String(err));
    });
  }, []);

  const editor = useEditor(
    {
      wasmUrl: '/ravz_ffi.wasm',
      extensions: tallyWebExtensionsConfig,
      keymap: tallyWebUserKeymap,
      initialDocumentJson: buildRichShowcaseDocumentJson(),
      onTransaction(ev) {
        setRevision(ev.revision);
      },
      onDocumentChange(ev) {
        setDocChangesCount((c) => c + 1);
        setSaveStatus(`Modified (rev ${ev.revision})`);
      },
    },
    [],
  );

  // Host application optionally hydrates any previously persisted document from Host DB on startup
  useEffect(() => {
    if (!editor) return;
    let cancelled = false;
    void hostDb.loadDocument().then((record) => {
      if (!cancelled && record) {
        const validation = editor.validateDocument(record.serializedJson);
        if (validation.valid) {
          editor.loadSerialized(record.serializedJson);
          setSaveStatus(`Loaded Host DB rev ${record.revision}`);
        }
      }
    });
    return () => {
      cancelled = true;
    };
  }, [editor]);

  const handleSaveToHost = useCallback(async () => {
    if (!editor) return;
    const serialized = editor.exportSerialized();
    const rec = await hostDb.saveDocument(serialized, editor.getRevision());
    setSaveStatus(`Saved Host DB (${rec.byteLength} B @ rev ${rec.revision})`);
  }, [editor]);

  const handleReloadFromHost = useCallback(async () => {
    if (!editor) return;
    const rec = await hostDb.loadDocument();
    if (!rec) {
      setSaveStatus('Host DB empty — nothing to reload');
      return;
    }
    editor.replaceDocument(rec.serializedJson);
    setSaveStatus(`Reloaded Host DB (rev ${rec.revision})`);
  }, [editor]);

  const handleSelectScalePreset = useCallback(
    (preset: string) => {
      if (!editor) return;
      if (preset === 'showcase') {
        editor.loadSerialized(buildRichShowcaseDocumentJson());
      } else {
        const count = Number.parseInt(preset, 10);
        if (Number.isFinite(count) && count > 0) {
          editor.loadSerialized(buildScaleBenchmarkDocumentJson(count));
        }
      }
      setSaveStatus(`Loaded preset: ${preset}`);
    },
    [editor],
  );

  const theme = dark ? tallyWebDarkTheme : tallyWebLightTheme;

  if (wasmError) {
    return (
      <div style={{ padding: 32, fontFamily: 'sans-serif', color: '#B91C1C' }}>
        <h2>Failed to load Ravz WASM engine</h2>
        <p>{wasmError}</p>
      </div>
    );
  }

  if (!editor) {
    return (
      <div style={{ padding: 48, textAlign: 'center', fontFamily: 'sans-serif', color: '#6B7280' }}>
        Loading Ravz Pure-Rust WASM Engine...
      </div>
    );
  }

  return (
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        height: '100vh',
        backgroundColor: theme.colors.background,
        color: theme.colors.textPrimary,
      }}
    >
      <WebEditorHeader
        editor={editor}
        theme={theme}
        revision={revision}
        docChangesCount={docChangesCount}
        saveStatus={saveStatus}
        locked={locked}
        dark={dark}
        onSaveToHost={() => void handleSaveToHost()}
        onReloadFromHost={() => void handleReloadFromHost()}
        onExportJson={() => setExportedModalJson(editor.exportSerialized())}
        onSelectScalePreset={handleSelectScalePreset}
        onToggleLock={() => {
          const next = !locked;
          setLocked(next);
          editor.setReadOnly(next);
        }}
        onToggleDark={() => setDark((d) => !d)}
      />

      <div style={{ flex: 1, minHeight: 0 }}>
        <EditorSurface
          editor={editor}
          theme={theme}
          readOnly={locked}
          showDocumentTitle={true}
          toolbarItems={tallyWebToolbarItems}
          slashCommands={tallyWebSlashItems}
          keymap={tallyWebUserKeymap}
          virtualization="auto"
        />
      </div>

      {exportedModalJson !== null ? (
        <ExportJsonModal
          json={exportedModalJson}
          theme={theme}
          onClose={() => setExportedModalJson(null)}
        />
      ) : null}
    </div>
  );
}

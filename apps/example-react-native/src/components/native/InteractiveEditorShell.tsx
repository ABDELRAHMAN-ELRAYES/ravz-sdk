import { useEffect, useMemo, useState } from 'react';
import { Pressable, Text, View } from 'react-native';
import { EditorSurface, createEditor } from '@ravz/react-native';
import type { RavzEditor } from '@ravz/react-native';
import { buildRichShowcaseDocumentJson, buildScaleBenchmarkDocumentJson } from '../../data';
import {
  tallyDarkTheme,
  tallyExtensionsConfig,
  tallyLightTheme,
  tallySlashItems,
  tallyToolbarItems,
  tallyUserKeymap,
} from '../../extensions/native';
import { hostDb } from '../../persistence';

export interface InteractiveEditorShellProps {
  readonly dark: boolean;
  readonly onToggleDark: () => void;
}

export function InteractiveEditorShell(props: InteractiveEditorShellProps) {
  const [locked, setLocked] = useState(false);
  const [revision, setRevision] = useState(0);
  const [saveLabel, setSaveLabel] = useState('Synced');

  const editor: RavzEditor = useMemo(
    () =>
      createEditor({
        extensions: tallyExtensionsConfig,
        keymap: tallyUserKeymap,
        initialDocumentJson: buildRichShowcaseDocumentJson(),
        onTransaction(ev) {
          setRevision(ev.revision);
        },
        onDocumentChange(ev) {
          setSaveLabel(`Modified (rev ${ev.revision})`);
        },
      }),
    [],
  );

  useEffect(() => {
    return () => {
      editor.destroy();
    };
  }, [editor]);

  const theme = props.dark ? tallyDarkTheme : tallyLightTheme;

  return (
    <>
      <View
        style={{
          flexDirection: 'row',
          justifyContent: 'space-between',
          alignItems: 'center',
          paddingHorizontal: 14,
          paddingVertical: 10,
          borderBottomWidth: 1,
          borderColor: theme.colors.border,
        }}
      >
        <View>
          <Text style={{ color: theme.colors.textPrimary, fontWeight: '700', fontSize: 13 }}>
            Ravz Expo · rev {revision}
          </Text>
          <Text style={{ color: theme.colors.textMuted, fontSize: 11 }}>{saveLabel}</Text>
        </View>
        <View style={{ flexDirection: 'row', gap: 10 }}>
          <Pressable
            onPress={() => {
              void hostDb.saveDocument(editor.exportSerialized(), editor.getRevision()).then((r) => {
                setSaveLabel(`Saved rev ${r.revision}`);
              });
            }}
          >
            <Text style={{ color: theme.colors.accent, fontSize: 12 }}>Save</Text>
          </Pressable>
          <Pressable onPress={() => setLocked((r) => !r)}>
            <Text style={{ color: theme.colors.accent, fontSize: 12 }}>
              {locked ? 'Unlock' : 'Lock'}
            </Text>
          </Pressable>
          <Pressable onPress={props.onToggleDark}>
            <Text style={{ color: theme.colors.accent, fontSize: 12 }}>
              {props.dark ? 'Light' : 'Dark'}
            </Text>
          </Pressable>
          <Pressable onPress={() => editor.loadSerialized(buildScaleBenchmarkDocumentJson(1000))}>
            <Text style={{ color: theme.colors.accent, fontSize: 12 }}>1k</Text>
          </Pressable>
        </View>
      </View>

      <EditorSurface
        editor={editor}
        theme={theme}
        readOnly={locked}
        showDocumentTitle={true}
        toolbarItems={tallyToolbarItems}
        slashCommands={tallySlashItems}
        keymap={tallyUserKeymap}
        virtualization="tier1"
      />
    </>
  );
}

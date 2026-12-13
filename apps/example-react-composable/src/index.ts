/**
 * Complete Custom Composable Editor Proof Application (`apps/example-react-composable/src/index.ts`, §13.4).
 *
 * Built EXCLUSIVELY from the public entrypoints of `@ravz/core`, `@ravz/web`, and `@ravz/react`
 * (enforced by `tools/arch-check/verify-phase0-rules.mjs`).
 * Also serves as the compiled source of code snippets in `docs/guides/composable-editor.md`.
 */

import {
  createElement,
  useMemo,
  useState,
  type ReactElement,
} from 'react';
import {
  defineExtension,
  type CoreWasmLoadOptions,
  type DocumentStoragePort,
  type ExtensionHandlerPort,
  type StoredDocumentSnapshot,
} from '@ravz/core';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  EditorContent,
  MenuItem,
  MenuSeparator,
  RavzProvider,
  SelectionToolbar,
  Toolbar,
  ToolbarButton,
  ToolbarDropdown,
  ToolbarGroup,
  ToolbarSeparator,
  ToolbarToggle,
  Tooltip,
  TooltipContent,
  TooltipTrigger,
  useCommand,
  useCommands,
  useDiagnostics,
  useEditor,
  useEditorEvent,
  useEditorStatus,
  useUiItems,
  type IslandComponentProps,
  type IslandRendererMap,
} from '@ravz/react';

// ---GUIDE-SNIPPET:extensions-and-islands-start---
export const calloutBannerExtension = defineExtension({
  id: 'demo.callout',
  version: '1.0.0',
  ravzApi: '^1.0',
  priority: 15,
  capabilities: ['schema', 'commands', 'keymaps', 'ui_items', 'node_views'],
  metadata: {
    displayName: 'Demo Callout Island',
    description: 'Interactive React island block with keyboard selection and isolated inner controls.',
  },
  contributes: {
    blocks: [
      {
        kind: 'demo.callout.card',
        kindVersion: 1,
        textCapability: 'none',
        properties: [
          {
            name: 'severity',
            type: 'enum',
            allowed: ['info', 'warning'],
            default: 'info',
            required: false,
          },
          {
            name: 'note',
            type: 'string',
            default: 'Action item inside isolated React island',
            required: false,
          },
        ],
      },
    ],
    nodeViews: [
      {
        blockKind: 'demo.callout.card',
        semanticsRole: 'island',
        mode: 'island',
        island: {
          fallbackPlaceholder: '[Callout Card]',
          focusable: true,
          accessibleLabelProp: 'note',
        },
      },
    ],
    commands: [
      {
        id: 'demo.callout.insert',
        when: 'editable',
        template: [
          {
            op: 'insert_block',
            blockType: 'demo.callout.card',
            properties: {
              severity: 'info',
              note: 'Action item inside isolated React island',
            },
          },
        ],
      },
    ],
    keymaps: [
      {
        id: 'demo.callout.shortcut',
        chord: 'Mod+Shift+C',
        command: 'demo.callout.insert',
        when: 'editable',
      },
    ],
    uiItems: [
      {
        id: 'demo.callout.toolbar',
        kind: 'button',
        group: 'insert',
        order: 10,
        label: 'Insert Callout',
        accessibleName: 'Insert Callout Island',
        command: 'demo.callout.insert',
      },
    ],
  },
});

export const timestampHandlerExtension = defineExtension({
  id: 'demo.timestamp',
  version: '1.0.0',
  ravzApi: '^1.0',
  usesExperimental: true,
  capabilities: ['commands', 'handlers', 'ui_items'],
  handlers: ['insert_iso_date'],
  metadata: {
    displayName: 'Deterministic Timestamp',
    description: 'Inserts a deterministic ISO-8601 date string at the cursor.',
  },
  contributes: {
    commands: [
      {
        id: 'demo.timestamp.insert',
        when: 'editable',
        handler: 'insert_iso_date',
      },
    ],
    uiItems: [
      {
        id: 'demo.timestamp.toolbar',
        kind: 'button',
        group: 'insert',
        order: 20,
        label: 'Insert Date',
        accessibleName: 'Insert Date (ISO-8601)',
        command: 'demo.timestamp.insert',
      },
    ],
  },
});

export const demoTimestampHandlerPort: ExtensionHandlerPort = {
  identity: 'demo.timestamp.handler@1.0.0',
  invokeCommand(handlerName) {
    if (handlerName !== 'insert_iso_date') {
      return { status: 'not_applicable' };
    }
    return {
      status: 'propose',
      ops: [{ op: 'insert_text_at_cursor', text: '2026-12-06' }],
      elapsedUs: 10,
    };
  },
};

export function CalloutIslandView(props: IslandComponentProps): ReactElement {
  const [ackCount, setAckCount] = useState(0);
  const severity = String(props.props.severity ?? 'info');
  const note = String(props.props.note ?? '');

  return createElement(
    'div',
    { 'data-testid': 'callout-island-inner', 'data-severity': severity },
    createElement('strong', null, `[${severity.toUpperCase()}] `),
    createElement('span', null, note),
    createElement(
      'button',
      {
        type: 'button',
        'aria-label': `Ack (${ackCount}) — acknowledge callout inside island`,
        onClick: () => setAckCount((c) => c + 1),
      },
      `Ack (${ackCount})`,
    ),
  );
}
// ---GUIDE-SNIPPET:extensions-and-islands-end---

// ---GUIDE-SNIPPET:custom-toolbar-start---
function FormattingAndExtensionToolbar(props: {
  readonly readOnly: boolean;
  readonly onToggleReadOnly: () => void;
  readonly onReplaceDocument: () => void;
}): ReactElement {
  const bold = useCommand('mark:bold');
  const italic = useCommand('mark:italic');
  const underline = useCommand('mark:underline');
  const code = useCommand('mark:code');
  const undo = useCommand('Undo');
  const redo = useCommand('Redo');
  const { dispatch, executeExtensionCommand, commands } = useCommands();
  const extensionToolbarItems = useUiItems('button');

  const [linkDialogOpen, setLinkDialogOpen] = useState(false);
  const [linkHref, setLinkHref] = useState('https://example.com/docs');

  return createElement(
    Toolbar,
    { 'aria-label': 'Document formatting toolbar' },
    createElement(
      ToolbarGroup,
      { 'aria-label': 'History' },
      createElement(
        Tooltip,
        null,
        createElement(
          TooltipTrigger,
          null,
          createElement(
            ToolbarButton,
            { 'aria-label': 'Undo', disabled: !undo.enabled, onClick: () => undo.run() },
            'Undo',
          ),
        ),
        createElement(TooltipContent, null, 'Undo last edit (Mod+Z)'),
      ),
      createElement(
        ToolbarButton,
        { 'aria-label': 'Redo', disabled: !redo.enabled, onClick: () => redo.run() },
        'Redo',
      ),
    ),
    createElement(ToolbarSeparator, null),
    createElement(
      ToolbarGroup,
      { 'aria-label': 'Inline marks' },
      createElement(
        ToolbarToggle,
        {
          'aria-label': 'Bold',
          pressed: bold.active,
          disabled: !bold.enabled,
          onPressedChange: () => bold.run(),
        },
        'Bold',
      ),
      createElement(
        ToolbarToggle,
        {
          'aria-label': 'Italic',
          pressed: italic.active,
          disabled: !italic.enabled,
          onPressedChange: () => italic.run(),
        },
        'Italic',
      ),
      createElement(
        ToolbarToggle,
        {
          'aria-label': 'Underline',
          pressed: underline.active,
          disabled: !underline.enabled,
          onPressedChange: () => underline.run(),
        },
        'Underline',
      ),
      createElement(
        ToolbarToggle,
        {
          'aria-label': 'Inline Code',
          pressed: code.active,
          disabled: !code.enabled,
          onPressedChange: () => code.run(),
        },
        'Code',
      ),
    ),
    createElement(ToolbarSeparator, null),
    createElement(
      ToolbarDropdown,
      {
        triggerLabel: 'More — insert block or action',
        triggerChildren: 'More',
        disabled: props.readOnly,
      },
      createElement(
        MenuItem,
        {
          onSelect: () => {
            dispatch(commands.insertBlockAfter('core.heading', { level: 2 }));
          },
        },
        'Insert Heading 2',
      ),
      createElement(MenuSeparator, null),
      createElement(
        MenuItem,
        {
          onSelect: () => props.onReplaceDocument(),
        },
        'Replace With Template',
      ),
    ),
    // Consumer-owned Link Dialog
    createElement(
      Dialog,
      {
        open: linkDialogOpen,
        onOpenChange: setLinkDialogOpen,
        returnFocusToEditorOnClose: true,
      },
      createElement(
        DialogTrigger,
        { 'aria-label': 'Insert Link', disabled: props.readOnly },
        'Link',
      ),
      createElement(
        DialogContent,
        null,
        createElement(DialogTitle, null, 'Apply Hyperlink'),
        createElement(DialogDescription, null, 'Enter an allowed https:, mailto:, or relative URL.'),
        createElement('input', {
          type: 'url',
          'aria-label': 'Destination URL',
          value: linkHref,
          onChange: (ev: { target: { value: string } }) => setLinkHref(ev.target.value),
        }),
        createElement(
          'button',
          {
            type: 'button',
            onClick: () => {
              dispatch(commands.applyLink(linkHref));
              setLinkDialogOpen(false);
            },
          },
          'Apply Link',
        ),
        createElement(DialogClose, null, 'Cancel'),
      ),
    ),
    createElement(ToolbarSeparator, null),
    // Extension-contributed UI items rendered strictly as plain text (`§13.3.2`)
    createElement(
      ToolbarGroup,
      { 'aria-label': 'Extensions' },
      ...extensionToolbarItems.map((item) =>
        createElement(
          ToolbarButton,
          {
            key: item.id,
            'aria-label': item.accessibleName,
            disabled: !item.enabled,
            active: item.active,
            onClick: () => {
              if (item.commandId) executeExtensionCommand(item.commandId);
            },
          },
          item.label,
        ),
      ),
    ),
    createElement(ToolbarSeparator, null),
    createElement(
      ToolbarToggle,
      {
        'aria-label': props.readOnly ? 'Read-Only mode toggle' : 'Editable mode toggle',
        pressed: props.readOnly,
        onPressedChange: () => props.onToggleReadOnly(),
        returnFocusToEditor: false,
      },
      props.readOnly ? 'Read-Only' : 'Editable',
    ),
  );
}
// ---GUIDE-SNIPPET:custom-toolbar-end---

function FloatingSelectionActions(): ReactElement {
  const bold = useCommand('mark:bold');
  const italic = useCommand('mark:italic');
  return createElement(
    SelectionToolbar,
    { 'aria-label': 'Selection quick formatting' },
    createElement(
      ToolbarToggle,
      {
        'aria-label': 'Quick Bold',
        pressed: bold.active,
        disabled: !bold.enabled,
        onPressedChange: () => bold.run(),
      },
      'B',
    ),
    createElement(
      ToolbarToggle,
      {
        'aria-label': 'Quick Italic',
        pressed: italic.active,
        disabled: !italic.enabled,
        onPressedChange: () => italic.run(),
      },
      'I',
    ),
  );
}

function ReadyWorkspaceShell(props: {
  readonly readOnly: boolean;
  readonly onToggleReadOnly: () => void;
  readonly storagePort?: DocumentStoragePort | undefined;
}): ReactElement {
  const editor = useEditor();
  const diagnostics = useDiagnostics();
  const [acknowledgedRev, setAcknowledgedRev] = useState<string | null>(null);

  const islandMap: IslandRendererMap = useMemo(
    () => ({
      'demo.callout.card': CalloutIslandView,
    }),
    [],
  );

  // Honest storage integration: records host acknowledgement only AFTER async `saveSnapshot` resolves (`§2.4`)
  useEditorEvent('change', (_events, snap) => {
    if (!props.storagePort) return;
    const exported = editor.exportDocument(true);
    const snapshot: StoredDocumentSnapshot = {
      documentBytes: new TextEncoder().encode(exported.documentJson),
      revision: snap.revision,
      storageVersion: 'mem-v1',
      ...(exported.fingerprint ? { fingerprintHex: exported.fingerprint } : {}),
    };
    Promise.resolve(props.storagePort.saveSnapshot(snapshot)).then(() => {
      setAcknowledgedRev(snap.revision);
    });
  });

  const handleReplaceWithTemplate = (): void => {
    const exported = editor.exportDocument(false);
    editor.replaceDocument(exported.documentJson, 'strict');
  };

  return createElement(
    'div',
    { 'data-testid': 'composable-workspace' },
    createElement(FormattingAndExtensionToolbar, {
      readOnly: props.readOnly,
      onToggleReadOnly: props.onToggleReadOnly,
      onReplaceDocument: handleReplaceWithTemplate,
    }),
    createElement(FloatingSelectionActions, null),
    createElement(EditorContent, {
      accessibleName: 'Composable document body',
      placeholder: 'Start writing...',
      readOnly: props.readOnly,
      islands: islandMap,
    }),
    acknowledgedRev !== null
      ? createElement(
          'div',
          { 'data-testid': 'storage-ack-revision', 'aria-live': 'off' },
          `Host storage acknowledged rev ${acknowledgedRev}`,
        )
      : null,
    createElement(
      'aside',
      { 'aria-label': 'Editor diagnostics', 'data-testid': 'diagnostics-panel' },
      diagnostics.length === 0
        ? 'No diagnostics'
        : diagnostics.map((d, idx) =>
            createElement('div', { key: `${d.code}-${idx}`, 'data-diag-code': d.code }, `${d.code}: ${d.detail}`),
          ),
    ),
  );
}

function ComposableEditorInner(props: {
  readonly readOnly: boolean;
  readonly onToggleReadOnly: () => void;
  readonly storagePort?: DocumentStoragePort | undefined;
}): ReactElement {
  const { status, isReady, error } = useEditorStatus();
  if (status === 'error') {
    return createElement('div', { role: 'alert' }, `Editor failed to initialize: ${error?.code}`);
  }
  if (!isReady) {
    return createElement('div', { 'data-testid': 'editor-loading' }, `Status: ${status}`);
  }
  return createElement(ReadyWorkspaceShell, props);
}

// ---GUIDE-SNIPPET:provider-setup-start---
export interface ComposableEditorAppProps {
  readonly wasm?: CoreWasmLoadOptions | undefined;
  readonly storagePort?: DocumentStoragePort | undefined;
  readonly initialReadOnly?: boolean | undefined;
}

export function ComposableEditorApp(props: ComposableEditorAppProps): ReactElement {
  const [readOnly, setReadOnly] = useState(Boolean(props.initialReadOnly));

  const createOptions = useMemo(
    () => ({
      offsetUnit: 'utf16' as const,
      extensions: [calloutBannerExtension, timestampHandlerExtension],
      extensionHandlers: {
        'demo.timestamp': demoTimestampHandlerPort,
      },
      ...(props.wasm ? { wasm: props.wasm } : {}),
    }),
    [props.wasm],
  );

  return createElement(
    RavzProvider,
    { createOptions },
    createElement(ComposableEditorInner, {
      readOnly,
      onToggleReadOnly: () => setReadOnly((r) => !r),
      storagePort: props.storagePort,
    }),
  );
}
// ---GUIDE-SNIPPET:provider-setup-end---

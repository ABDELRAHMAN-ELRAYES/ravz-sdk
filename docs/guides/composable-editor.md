# Building a Custom Composable Editor with `@ravz/react` and `@ravz/web`

> Every code snippet in this guide is mechanically extracted from and drift-checked against [apps/example-react-composable/src/index.ts](../../apps/example-react-composable/src/index.ts).

---

## 1. Core Integration Principles

1. **Engine Authority (`ADR-W01`, `ADR-W04`):** Do not pass a React `value` prop on every keystroke. Pass initial JSON once via `createOptions.documentJson`, observe commits via `useEditorEvent` / `editor.exportDocument()`, and use `editor.replaceDocument()` only when switching entire documents.
2. **Empty Host Container (`ADR-W06`):** `<EditorContent />` renders one empty `<div data-ravz-host="true">` on both server and client; `@ravz/web` owns all editable block DOM nodes inside.
3. **Zero Shipped CSS (`ADR-W11`):** Target `[data-ravz-*]` (`DOM_CONTRACT_ATTRIBUTES`) and `[data-state]` / `[data-disabled]` / `[data-active]` in your own CSS Modules, Tailwind classes, or design system.

---

## 2. Provider Setup & Ownership (`RavzProvider`)

```ts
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
```

---

## 3. Declarative Extensions, Host Handlers & Isolated React Islands

```ts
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
```

---

## 4. Accessible Headless Toolbar, Dropdown Menu, Dialog & Extension Items

```ts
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
```

---

## 5. Framework-Free Vanilla DOM Usage (`@ravz/web` Only)

Applications without React mount `createSurface(container, { editor, accessibleName })` directly from `@ravz/web` — see [apps/playground-web/src/vanilla.ts](../../apps/playground-web/src/vanilla.ts).

import assert from 'node:assert/strict';
import test from 'node:test';

import { DEFAULT_KIT_MESSAGES } from '../src/i18n/en';
import {
  ARABIC_TEST_MESSAGES,
  createPseudoLocaleMessages,
  formatRefusalReason,
  formatSlashResultCount,
  resolveMessages,
} from '../src/i18n/format';
import { classifyContainerWidth } from '../src/toolbar/config';
import { resolveToolbar } from '../src/toolbar/resolve';

function makeBaseInput(overrides = {}) {
  return {
    capabilities: {
      activeBlockId: '1',
      activeBlockType: 'core.paragraph',
      headingLevel: null,
      todoChecked: null,
      activeLink: null,
      activeMarks: [],
      partialMarks: [],
      canToggleMarks: true,
      canUndo: true,
      canRedo: false,
      canIndent: false,
      canOutdent: false,
      canSplit: true,
      isComposing: false,
      readOnly: false,
      tableContext: null,
      refusalReasons: {
        Redo: 'HIS-NOTHING-TO-REDO',
        IndentBlock: 'CMD-CANNOT-EXECUTE',
        OutdentBlock: 'CMD-CANNOT-EXECUTE',
      },
      ...(overrides.capabilities ?? {}),
    },
    schemaFeatures: {
      blockKinds: [
        'core.paragraph',
        'core.heading',
        'core.bullet_list_item',
        'core.numbered_list_item',
        'core.todo_item',
        'core.quote',
        'core.callout',
        'core.code',
        'core.divider',
        'core.image',
        'core.table',
      ],
      headingLevels: [1, 2, 3],
      hasAlignment: false,
      marks: ['bold', 'italic', 'underline', 'strikethrough', 'code', 'link'],
      ...(overrides.schemaFeatures ?? {}),
    },
    mode: overrides.mode ?? 'editable',
    size: overrides.size ?? 'wide',
    extensionItems: overrides.extensionItems ?? [],
    messages: overrides.messages ?? DEFAULT_KIT_MESSAGES,
    platform: overrides.platform ?? 'standard',
    shortcuts: overrides.shortcuts ?? { bold: 'Ctrl+B', undo: 'Ctrl+Z' },
    hasAssetAdapter: overrides.hasAssetAdapter ?? false,
    customContext: overrides.customContext,
    onCallbackError: overrides.onCallbackError,
  };
}

test('resolveToolbar: unsupported features are omitted completely (alignment, image without adapter, missing callout)', () => {
  const res = resolveToolbar('default', makeBaseInput());
  const allIds = [
    ...res.visible.filter((e) => e.type === 'control').map((e) => e.id),
    ...res.overflow.map((e) => e.id),
  ];
  assert.ok(!allIds.includes('align-left'), 'alignment absent when schema hasAlignment=false');
  assert.ok(!allIds.includes('align-center'));
  assert.ok(!allIds.includes('align-right'));
  assert.ok(!allIds.includes('image'), 'image absent without AssetAdapter');
  assert.ok(allIds.includes('callout'), 'callout present when in schema');

  // Remove callout from schema, enable alignment and asset adapter
  const res2 = resolveToolbar(
    'default',
    makeBaseInput({
      schemaFeatures: {
        blockKinds: ['core.paragraph', 'core.heading', 'core.image'],
        headingLevels: [1, 2, 3],
        hasAlignment: true,
        marks: ['bold', 'italic'],
      },
      hasAssetAdapter: true,
    }),
  );
  const allIds2 = [
    ...res2.visible.filter((e) => e.type === 'control').map((e) => e.id),
    ...res2.overflow.map((e) => e.id),
  ];
  assert.ok(allIds2.includes('align-left'), 'alignment present when schema supports alignment');
  assert.ok(allIds2.includes('image'), 'image present when AssetAdapter is supplied');
  assert.ok(!allIds2.includes('callout'), 'callout omitted when absent from schema');
  assert.ok(!allIds2.includes('underline'), 'underline omitted when absent from schema marks');
});

test('resolveToolbar: unavailable controls are disabled with localized refusal reasons and mixed toggle state', () => {
  const res = resolveToolbar(
    'default',
    makeBaseInput({
      capabilities: {
        activeMarks: ['bold'],
        partialMarks: ['italic'],
        canUndo: false,
        canRedo: false,
        refusalReasons: { Undo: 'HIS-NOTHING-TO-UNDO', Redo: 'HIS-NOTHING-TO-REDO' },
      },
    }),
  );
  const byId = new Map(
    res.visible.filter((e) => e.type === 'control').map((e) => [e.id, e]),
  );
  assert.equal(byId.get('bold')?.activeState, 'on');
  assert.equal(byId.get('italic')?.activeState, 'mixed');
  assert.equal(byId.get('underline')?.activeState, 'off');
  assert.equal(byId.get('undo')?.disabled, true);
  assert.equal(byId.get('undo')?.refusalCode, 'HIS-NOTHING-TO-UNDO');
  assert.equal(byId.get('undo')?.disabledReason, DEFAULT_KIT_MESSAGES['refusal.HIS-NOTHING-TO-UNDO']);
});

test('resolveToolbar: separator collapse, no duplicates, and readOnly hide vs disable', () => {
  const res = resolveToolbar(
    {
      items: [
        { type: 'separator' },
        { type: 'separator' },
        'bold',
        'bold', // duplicate
        { type: 'separator' },
        { type: 'separator' },
        { type: 'group', id: 'empty-align', items: ['align-left'] }, // omitted -> empty group
        { type: 'separator' },
        'italic',
        { type: 'separator' },
      ],
    },
    makeBaseInput(),
  );
  assert.equal(res.visible[0]?.type, 'control', 'no leading separator');
  assert.equal(res.visible[res.visible.length - 1]?.type, 'control', 'no trailing separator');
  for (let i = 1; i < res.visible.length; i += 1) {
    assert.ok(
      !(res.visible[i]?.type === 'separator' && res.visible[i - 1]?.type === 'separator'),
      'no doubled separators',
    );
  }
  const controlIds = res.visible.filter((e) => e.type === 'control').map((e) => e.id);
  assert.deepEqual(controlIds, ['bold', 'italic']);
  assert.ok(res.warnings.some((w) => w.includes('Duplicate toolbar item id')));

  const hiddenReadOnly = resolveToolbar({ preset: 'default', readOnly: 'hide' }, makeBaseInput({ mode: 'readOnly' }));
  assert.equal(hiddenReadOnly.visible.length, 0);
  assert.equal(hiddenReadOnly.overflow.length, 0);

  const disabledReadOnly = resolveToolbar(
    { preset: 'minimal', readOnly: 'disable' },
    makeBaseInput({ mode: 'readOnly' }),
  );
  const controls = disabledReadOnly.visible.filter((e) => e.type === 'control');
  assert.ok(controls.length > 0 && controls.every((c) => c.disabled && c.refusalCode === 'CMD-READ-ONLY'));
});

test('resolveToolbar: wider container ALWAYS shows a superset of narrower container + overflow completeness', () => {
  const inputBase = makeBaseInput({ hasAssetAdapter: true });
  let prevVisibleSet = new Set();
  let expectedTotalControls = null;

  for (let width = 80; width <= 1200; width += 24) {
    const res = resolveToolbar('default', {
      ...inputBase,
      size: { containerWidthPx: width },
    });
    const visControls = res.visible.filter((e) => e.type === 'control').map((e) => e.id);
    const ovfControls = res.overflow.map((e) => e.id);

    // Every control appears in exactly one of visible or overflow
    const union = new Set([...visControls, ...ovfControls]);
    assert.equal(union.size, visControls.length + ovfControls.length, `width=${width}: no duplicate across visible/overflow`);
    if (expectedTotalControls === null) {
      expectedTotalControls = union.size;
    } else {
      assert.equal(union.size, expectedTotalControls, `width=${width}: total controls invariant`);
    }

    // Wider-shows-superset invariant
    for (const prevId of prevVisibleSet) {
      assert.ok(
        visControls.includes(prevId),
        `width=${width}: lost previously visible item '${prevId}' when container widened`,
      );
    }
    prevVisibleSet = new Set(visControls);
  }
});

test('resolveToolbar: referential stability preserves unchanged control objects', () => {
  const input1 = makeBaseInput({ capabilities: { activeMarks: [] } });
  const r1 = resolveToolbar('minimal', input1);
  const input2 = makeBaseInput({ capabilities: { activeMarks: ['bold'] } });
  const r2 = resolveToolbar('minimal', input2, r1);

  const r1Bold = r1.visible.find((e) => e.type === 'control' && e.id === 'bold');
  const r2Bold = r2.visible.find((e) => e.type === 'control' && e.id === 'bold');
  const r1Italic = r1.visible.find((e) => e.type === 'control' && e.id === 'italic');
  const r2Italic = r2.visible.find((e) => e.type === 'control' && e.id === 'italic');

  assert.notEqual(r1Bold, r2Bold, 'changed control gets new object');
  assert.equal(r1Italic, r2Italic, 'unchanged control retains exact object reference');
});

test('resolveToolbar: extension item merging, conflict warning, and custom item error isolation', () => {
  const errors = [];
  const res = resolveToolbar(
    {
      items: [
        'bold',
        {
          type: 'custom-button',
          id: 'throws-when',
          label: { text: 'Broken' },
          onSelect: () => {},
          when: () => {
            throw new Error('boom');
          },
        },
        {
          type: 'custom-button',
          id: 'ok-custom',
          label: { text: 'Custom Action' },
          onSelect: () => {},
        },
      ],
    },
    makeBaseInput({
      customContext: {
        run: () => ({ status: 'applied' }),
        canRun: () => true,
        capabilities: makeBaseInput().capabilities,
        selection: { kind: 'none' },
        mode: 'editable',
      },
      onCallbackError: (id, err) => errors.push({ id, err }),
      extensionItems: [
        {
          id: 'bold', // collides with built-in
          extensionId: 'acme.ext',
          kind: 'toolbar',
          group: 'ext',
          order: 1,
          label: 'Fake Bold',
          accessibleName: 'Fake Bold',
          commandId: 'acme.bold',
          enabled: true,
          active: false,
          icon: null,
          i18nKey: null,
          shortcutHint: null,
          tooltip: null,
        },
        {
          id: 'acme.alert',
          extensionId: 'acme.ext',
          kind: 'toolbar',
          group: 'ext',
          order: 2,
          label: 'Insert Alert',
          accessibleName: 'Insert Alert',
          commandId: 'acme.alert.insert',
          enabled: false,
          active: false,
          icon: null,
          i18nKey: null,
          shortcutHint: 'Ctrl+Alt+A',
          tooltip: null,
        },
      ],
    }),
  );

  const ids = res.visible.filter((e) => e.type === 'control').map((e) => e.id);
  assert.deepEqual(ids, ['bold', 'ok-custom', 'acme.alert']);
  assert.equal(errors.length, 1);
  assert.equal(errors[0].id, 'throws-when');
  assert.ok(res.warnings.some((w) => w.includes("collided with an existing item")));
  const extCtrl = res.visible.find((e) => e.type === 'control' && e.id === 'acme.alert');
  assert.equal(extCtrl?.disabled, true);
  assert.equal(extCtrl?.disabledReason, DEFAULT_KIT_MESSAGES['refusal.CMD-CANNOT-EXECUTE']);
});

test('i18n: refusal fallback, Intl.PluralRules slash count, pseudo-locale, Arabic fixture, and size classes', () => {
  const msgs = resolveMessages(ARABIC_TEST_MESSAGES);
  assert.equal(msgs['toolbar.bold'], 'غامق');
  assert.equal(formatRefusalReason(DEFAULT_KIT_MESSAGES, 'TXT-UNSAFE-URL'), DEFAULT_KIT_MESSAGES['refusal.TXT-UNSAFE-URL']);
  assert.equal(formatRefusalReason(DEFAULT_KIT_MESSAGES, 'UNKNOWN-CODE'), DEFAULT_KIT_MESSAGES['refusal.default']);
  assert.equal(formatSlashResultCount(DEFAULT_KIT_MESSAGES, 0), 'No matching commands');
  assert.equal(formatSlashResultCount(DEFAULT_KIT_MESSAGES, 1), '1 command available');
  assert.equal(formatSlashResultCount(DEFAULT_KIT_MESSAGES, 5), '5 commands available');

  const pseudo = createPseudoLocaleMessages();
  assert.ok(pseudo['toolbar.bold'].startsWith('[') && pseudo['toolbar.bold'].endsWith(']'));
  assert.ok(pseudo['slash.resultsOther'].includes('{count}'), 'pseudo-locale preserves interpolation tokens');

  assert.equal(classifyContainerWidth(400), 'compact');
  assert.equal(classifyContainerWidth(600), 'regular');
  assert.equal(classifyContainerWidth(900), 'wide');
});

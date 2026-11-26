import {
  defineBlockExtension,
  defineCommand,
  defineInlineExtension,
} from '@ravz/react';
import { TallyBadgeWebPill } from './TallyBadgeWebPill';
import { TallyMetricCardWebRenderer } from './TallyMetricCardWebRenderer';

export const tallyMetricCardWebExtension = defineBlockExtension({
  typeId: 'tally.metric_card',
  textCapability: 'PlainText',
  childConstraint: { mode: 'Disallowed' },
  properties: [
    { name: 'score', kind: 'float', required: true, min: 0 },
    { name: 'trend', kind: 'enum', allowed: ['up', 'down'], default: 'up' },
    { name: 'label', kind: 'string', default: 'Monthly Recurring Revenue' },
  ],
  renderer: TallyMetricCardWebRenderer,
});

export const tallyBadgeWebExtension = defineInlineExtension({
  kind: 'tally.badge',
  attributes: [
    { name: 'id', kind: 'string', required: true },
    { name: 'label', kind: 'string', required: true },
  ],
  renderer: TallyBadgeWebPill,
});

export const tallyInsertMetricCommand = defineCommand({
  id: 'tally.insert_metric_card',
  action: {
    type: 'InsertBlockAfter',
    blockType: 'tally.metric_card',
    properties: { score: 98.6, trend: 'up', label: 'Activation Rate' },
  },
  shortcut: { key: 'm', mod: true, shift: true },
});

export const tallyInsertBadgeCommand = defineCommand({
  id: 'tally.insert_badge',
  action: {
    type: 'InsertInlineNode',
    kind: 'tally.badge',
    attrs: { id: 'q4', label: '@Q4-Target' },
  },
});

export const tallyWebExtensionsConfig = {
  blocks: [tallyMetricCardWebExtension],
  inlines: [tallyBadgeWebExtension],
  commands: [tallyInsertMetricCommand, tallyInsertBadgeCommand],
};

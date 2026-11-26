import type { KeyBinding, SlashCommandItem, ToolbarItemSpec } from '@ravz/react';

export const tallyWebToolbarItems: readonly ToolbarItemSpec[] = [
  {
    id: 'tally-badge',
    label: '@Q4-Target',
    accessibilityLabel: 'Insert Q4 Target Badge',
    command: { type: 'Custom', name: 'tally.insert_badge', args: {} },
  },
];

export const tallyWebSlashItems: readonly SlashCommandItem[] = [
  {
    id: 'tally-metric-card',
    label: 'Metric Card',
    description: 'Editable custom KPI metric widget',
    icon: '📊',
    keywords: 'metric kpi score tally card chart',
    command: { type: 'Custom', name: 'tally.insert_metric_card', args: {} },
  },
];

export const tallyWebUserKeymap: readonly KeyBinding[] = [
  {
    key: 'm',
    mod: true,
    shift: true,
    command: {
      type: 'Custom',
      name: 'tally.insert_metric_card',
      args: { score: 99.1, label: 'SLA Uptime' },
    },
  },
];

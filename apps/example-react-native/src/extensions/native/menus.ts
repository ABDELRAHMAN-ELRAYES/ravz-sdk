import type { KeyBinding, SlashCommandItem, ToolbarItemSpec } from '@ravz/react-native';

export const tallyToolbarItems: readonly ToolbarItemSpec[] = [
  {
    id: 'tally-metric',
    label: '+Metric',
    accessibilityLabel: 'Insert Tally Metric Card',
    command: { type: 'Custom', name: 'tally.insert_metric_card', args: {} },
  },
  {
    id: 'tally-badge',
    label: '+Badge',
    accessibilityLabel: 'Insert Q4 Target Badge',
    command: { type: 'Custom', name: 'tally.insert_badge', args: {} },
  },
];

export const tallySlashItems: readonly SlashCommandItem[] = [
  {
    id: 'tally-metric-card',
    label: 'Tally Metric Card',
    keywords: 'metric kpi score tally card',
    command: { type: 'Custom', name: 'tally.insert_metric_card', args: {} },
  },
];

export const tallyUserKeymap: readonly KeyBinding[] = [
  {
    key: 'm',
    mod: true,
    shift: true,
    command: {
      type: 'Custom',
      name: 'tally.insert_metric_card',
      args: { score: 99.9, label: 'SLA Uptime' },
    },
  },
];

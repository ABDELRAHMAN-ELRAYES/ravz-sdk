"use client";

/**
 * Shared 10-Color Semantic Palette & Recent-Color Tracker
 * (`@ravz/react-kit/src/surfaces/color-palette.ts`).
 */

export interface SemanticColorEntry {
  readonly id: string;
  readonly label: string;
  readonly textLabel: string;
  readonly bgLabel: string;
  readonly textSwatch: string;
  readonly bgSwatch: string;
}

export const SEMANTIC_COLORS: readonly SemanticColorEntry[] = Object.freeze([
  { id: 'default', label: 'Default', textLabel: 'Default text', bgLabel: 'Default background', textSwatch: '#1f2328', bgSwatch: 'transparent' },
  { id: 'gray', label: 'Gray', textLabel: 'Gray text', bgLabel: 'Gray background', textSwatch: '#787774', bgSwatch: '#f1f1ef' },
  { id: 'brown', label: 'Brown', textLabel: 'Brown text', bgLabel: 'Brown background', textSwatch: '#9f6b53', bgSwatch: '#f4eeee' },
  { id: 'orange', label: 'Orange', textLabel: 'Orange text', bgLabel: 'Orange background', textSwatch: '#d9730d', bgSwatch: '#fbecdd' },
  { id: 'yellow', label: 'Yellow', textLabel: 'Yellow text', bgLabel: 'Yellow background', textSwatch: '#cb912f', bgSwatch: '#fbf3db' },
  { id: 'green', label: 'Green', textLabel: 'Green text', bgLabel: 'Green background', textSwatch: '#448361', bgSwatch: '#edf3ec' },
  { id: 'blue', label: 'Blue', textLabel: 'Blue text', bgLabel: 'Blue background', textSwatch: '#337ea9', bgSwatch: '#e7f3f8' },
  { id: 'purple', label: 'Purple', textLabel: 'Purple text', bgLabel: 'Purple background', textSwatch: '#9065b0', bgSwatch: '#f6f3f9' },
  { id: 'pink', label: 'Pink', textLabel: 'Pink text', bgLabel: 'Pink background', textSwatch: '#c14c8a', bgSwatch: '#faf1f5' },
  { id: 'red', label: 'Red', textLabel: 'Red text', bgLabel: 'Red background', textSwatch: '#d44c47', bgSwatch: '#fdebec' },
]);

export interface RecentColorRecord {
  readonly kind: 'text' | 'bg';
  readonly id: string;
}

const recentColors: RecentColorRecord[] = [];
const MAX_RECENT_COLORS = 5;

export function recordRecentColor(kind: 'text' | 'bg', id: string): void {
  if (id === 'default') return;
  const idx = recentColors.findIndex((r) => r.kind === kind && r.id === id);
  if (idx !== -1) recentColors.splice(idx, 1);
  recentColors.unshift({ kind, id });
  if (recentColors.length > MAX_RECENT_COLORS) recentColors.length = MAX_RECENT_COLORS;
}

export function getRecentColors(): readonly RecentColorRecord[] {
  return recentColors;
}

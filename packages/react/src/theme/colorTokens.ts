export interface ColorSwatchOption {
  readonly token: string;
  readonly label: string;
  readonly lightText: string;
  readonly darkText: string;
  readonly lightBg: string;
  readonly darkBg: string;
}

export const COLOR_SWATCHES: readonly ColorSwatchOption[] = [
  {
    token: 'gray',
    label: 'Gray',
    lightText: '#787774',
    darkText: '#9B9B9B',
    lightBg: '#F1F1EF',
    darkBg: '#373737',
  },
  {
    token: 'brown',
    label: 'Brown',
    lightText: '#9F6B53',
    darkText: '#BA856F',
    lightBg: '#F4EEEE',
    darkBg: '#43302B',
  },
  {
    token: 'orange',
    label: 'Orange',
    lightText: '#D9730D',
    darkText: '#FFA344',
    lightBg: '#FBECDD',
    darkBg: '#593925',
  },
  {
    token: 'yellow',
    label: 'Yellow',
    lightText: '#CB912F',
    darkText: '#FFDC49',
    lightBg: '#FBF3DB',
    darkBg: '#594A24',
  },
  {
    token: 'green',
    label: 'Green',
    lightText: '#448361',
    darkText: '#4DAB9A',
    lightBg: '#EDF3EC',
    darkBg: '#243D30',
  },
  {
    token: 'blue',
    label: 'Blue',
    lightText: '#337EA9',
    darkText: '#529CCA',
    lightBg: '#E7F3F8',
    darkBg: '#1F3A4D',
  },
  {
    token: 'purple',
    label: 'Purple',
    lightText: '#9065B0',
    darkText: '#9A6DD7',
    lightBg: '#F6F3F9',
    darkBg: '#3A2C4B',
  },
  {
    token: 'pink',
    label: 'Pink',
    lightText: '#C14C8A',
    darkText: '#E255A1',
    lightBg: '#FAF1F5',
    darkBg: '#4B283B',
  },
  {
    token: 'red',
    label: 'Red',
    lightText: '#D44C47',
    darkText: '#FF7369',
    lightBg: '#FDEBEC',
    darkBg: '#52292A',
  },
];

export function resolveTextColor(color: string, isDark: boolean): string | undefined {
  const lower = color.trim().toLowerCase();
  const match = COLOR_SWATCHES.find(
    (s) => s.token === lower || (lower === 'amber' && s.token === 'yellow'),
  );
  if (match) return isDark ? match.darkText : match.lightText;
  if (/^#[0-9a-f]{3,8}$/i.test(lower)) return color;
  return undefined;
}

export function resolveHighlightColor(color: string, isDark: boolean): string | undefined {
  const lower = color.trim().toLowerCase();
  const match = COLOR_SWATCHES.find(
    (s) => s.token === lower || (lower === 'amber' && s.token === 'yellow'),
  );
  if (match) return isDark ? match.darkBg : match.lightBg;
  if (/^#[0-9a-f]{3,8}$/i.test(lower)) return color;
  return undefined;
}

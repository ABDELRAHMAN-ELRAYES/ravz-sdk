export function hexId(n: number): string {
  return n.toString(16).padStart(32, '0');
}

export function posKey(index: number): string {
  return `a${index.toString(36).padStart(5, '0')}`;
}

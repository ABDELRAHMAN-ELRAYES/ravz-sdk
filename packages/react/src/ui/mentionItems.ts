export interface MentionCandidateItem {
  readonly id: string;
  readonly label: string;
  readonly entityType: string;
  readonly subtitle?: string | undefined;
}

export const DEFAULT_MENTION_ITEMS: readonly MentionCandidateItem[] = [
  { id: 'u_ada', label: 'Ada Lovelace', entityType: 'user', subtitle: 'Principal Systems Architect' },
  { id: 'u_omar', label: 'Omar Al-Khayyam', entityType: 'user', subtitle: 'Staff Rust Engineer' },
  { id: 'u_lin', label: 'Lin Mei', entityType: 'user', subtitle: 'Design Systems Lead' },
  { id: 'doc_spec', label: 'Q4 Product Architecture', entityType: 'page', subtitle: 'Document' },
  { id: 'team_core', label: 'Editor Core Team', entityType: 'team', subtitle: 'Engineering' },
];

export function filterMentionItems(
  items: readonly MentionCandidateItem[],
  query: string,
): MentionCandidateItem[] {
  const q = query.trim().toLowerCase();
  if (!q) return [...items];
  return items.filter(
    (item) =>
      item.label.toLowerCase().includes(q) ||
      item.id.toLowerCase().includes(q) ||
      (item.subtitle ? item.subtitle.toLowerCase().includes(q) : false),
  );
}

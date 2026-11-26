import type { InlineRendererProps } from '@ravz/react';

export function TallyBadgeWebPill(props: InlineRendererProps) {
  const label = typeof props.attrs.label === 'string' ? props.attrs.label : '@tag';
  return (
    <span
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        padding: '0 6px',
        borderRadius: 4,
        backgroundColor: props.theme.colors.selectionFill,
        color: props.theme.colors.accent,
        fontWeight: 600,
        fontSize: '0.9em',
      }}
    >
      {label}
    </span>
  );
}

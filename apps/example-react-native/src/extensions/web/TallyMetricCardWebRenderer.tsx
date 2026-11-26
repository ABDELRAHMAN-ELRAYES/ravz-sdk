import type { CustomBlockRendererProps } from '@ravz/react';

export function TallyMetricCardWebRenderer(props: CustomBlockRendererProps) {
  const { block, readOnly, theme, actions } = props;
  const label = typeof block.properties.label === 'string' ? block.properties.label : 'Metric';
  const score = typeof block.properties.score === 'number' ? block.properties.score : 0;
  const trend = block.properties.trend === 'down' ? 'down' : 'up';

  return (
    <div
      data-ravz-custom-block="tally.metric_card"
      data-block-id={block.id}
      style={{
        padding: '14px 16px',
        borderRadius: theme.radii.md,
        border: `1px solid ${theme.colors.border}`,
        backgroundColor: theme.colors.surfaceElevated,
        display: 'flex',
        flexDirection: 'column',
        gap: 8,
        margin: '4px 0',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12 }}>
        {!readOnly ? (
          <input
            type="text"
            aria-label="Metric label"
            data-testid={`metric-label-${block.id}`}
            value={label}
            onChange={(ev) => actions.updateProperties({ label: ev.currentTarget.value })}
            style={{
              flex: 1,
              border: 'none',
              background: 'transparent',
              color: theme.colors.textSecondary,
              fontSize: 13,
              fontWeight: 600,
              outline: 'none',
              padding: 0,
            }}
          />
        ) : (
          <span style={{ color: theme.colors.textSecondary, fontSize: 13, fontWeight: 600 }}>
            {label}
          </span>
        )}

        <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
          {!readOnly ? (
            <>
              <button
                type="button"
                aria-label="Decrease score"
                data-testid={`metric-dec-${block.id}`}
                onClick={() =>
                  actions.updateProperties({ score: Math.max(0, Math.round((score - 1) * 10) / 10) })
                }
                style={{
                  width: 24,
                  height: 24,
                  borderRadius: 6,
                  border: `1px solid ${theme.colors.border}`,
                  background: theme.colors.surface,
                  color: theme.colors.textPrimary,
                  cursor: 'pointer',
                }}
              >
                -
              </button>
              <button
                type="button"
                aria-label="Increase score"
                data-testid={`metric-inc-${block.id}`}
                onClick={() =>
                  actions.updateProperties({ score: Math.round((score + 1) * 10) / 10 })
                }
                style={{
                  width: 24,
                  height: 24,
                  borderRadius: 6,
                  border: `1px solid ${theme.colors.border}`,
                  background: theme.colors.surface,
                  color: theme.colors.textPrimary,
                  cursor: 'pointer',
                }}
              >
                +
              </button>
            </>
          ) : null}

          <button
            type="button"
            disabled={readOnly}
            aria-label="Toggle metric trend"
            data-testid={`metric-trend-${block.id}`}
            onClick={() =>
              actions.updateProperties({
                trend: trend === 'up' ? 'down' : 'up',
              })
            }
            style={{
              padding: '3px 10px',
              borderRadius: theme.radii.pill,
              border: 'none',
              backgroundColor: theme.colors.selectionFill,
              color: theme.colors.accent,
              fontSize: 12,
              fontWeight: 600,
              cursor: readOnly ? 'default' : 'pointer',
            }}
          >
            {trend === 'up' ? '▲ Up' : '▼ Down'}
          </button>
        </div>
      </div>

      <div style={{ display: 'flex', alignItems: 'baseline', gap: 8 }}>
        {!readOnly ? (
          <input
            type="number"
            step="0.1"
            aria-label="Metric score"
            data-testid={`metric-score-${block.id}`}
            value={score}
            onChange={(ev) => {
              const parsed = Number.parseFloat(ev.currentTarget.value);
              if (Number.isFinite(parsed) && parsed >= 0) {
                actions.updateProperties({ score: parsed });
              }
            }}
            style={{
              width: 96,
              border: `1px solid ${theme.colors.border}`,
              borderRadius: 6,
              padding: '2px 8px',
              background: theme.colors.background,
              color: theme.colors.textPrimary,
              fontSize: 22,
              fontWeight: 700,
              outline: 'none',
            }}
          />
        ) : (
          <span style={{ color: theme.colors.textPrimary, fontSize: 24, fontWeight: 700 }}>
            {score.toFixed(1)}
          </span>
        )}
        <span style={{ color: theme.colors.textMuted, fontSize: 16, fontWeight: 600 }}>%</span>
      </div>

      {block.plainText ? (
        <div style={{ color: theme.colors.textSecondary, fontSize: 14 }}>{block.plainText}</div>
      ) : null}
    </div>
  );
}

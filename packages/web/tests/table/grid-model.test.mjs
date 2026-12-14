import assert from 'node:assert/strict';
import test from 'node:test';

import {
  applyColDelta,
  applyRowDelta,
  buildTablePropertiesPatch,
  clampColDelta,
  clampColumnWidth,
  clampRowDelta,
  maxRemovableTrailingCols,
  maxRemovableTrailingRows,
  moveColumn,
  moveRow,
  TABLE_MAX_COLS,
  TABLE_MIN_COL_WIDTH_PX,
  travelToSteps,
  withColumnWidth,
  withCompensatedWidths,
} from '../../src/table/grid-model.ts';

function grid(rows, extra = {}) {
  return {
    rowCount: rows.length,
    colCount: rows[0]?.length ?? 1,
    hasHeaderRow: false,
    rows: rows.map((r) => ({ cells: r.map((text) => ({ text })) })),
    ...extra,
  };
}

test('buildTablePropertiesPatch keeps aligned axis arrays only', () => {
  const g = grid([['a', 'b']], { columnWidths: [100, 120], rowColors: ['x', 'y'] });
  const p = buildTablePropertiesPatch(g, {});
  assert.deepEqual(p.column_widths, [100, 120]);
  assert.equal(p.row_colors, undefined, 'misaligned row colors dropped');
});

test('row delta adds empty rows and pads row colors', () => {
  const g = grid([['a', 'b'], ['', '']], { rowColors: ['', 'bg:red'] });
  const p = applyRowDelta(g, 3);
  assert.equal(p.rows.length, 5);
  assert.deepEqual(p.rows[4], ['', '']);
  assert.deepEqual(p.row_colors, ['', 'bg:red', '', '', '']);
});

test('row removal stops at first row with text', () => {
  const g = grid([['a'], ['b'], [''], ['']]);
  assert.equal(maxRemovableTrailingRows(g), 2);
  assert.equal(clampRowDelta(g, -5), -2);
  assert.equal(applyRowDelta(g, -5).rows.length, 2);
});

test('row removal never removes header row or last row', () => {
  const g = grid([[''], ['']], { hasHeaderRow: true });
  assert.equal(maxRemovableTrailingRows(g), 0);
  const single = grid([['']]);
  assert.equal(applyRowDelta(single, -1), null);
});

test('column removal stops at first column with text', () => {
  const g = grid([['a', '', ''], ['', 'x', '']]);
  assert.equal(maxRemovableTrailingCols(g), 1);
  assert.equal(clampColDelta(g, -3), -1);
  assert.equal(applyColDelta(g, -3).columns, 2);
});

test('column add respects max and pads per-column arrays', () => {
  const g = grid([['a', 'b']], { columnWidths: [100, 200], columnAlignments: ['left', 'center'] });
  const p = applyColDelta(g, 2);
  assert.equal(p.columns, 4);
  assert.deepEqual(p.column_widths, [100, 200, 180, 180]);
  assert.deepEqual(p.column_alignments, ['left', 'center', 'left', 'left']);
  const full = grid([Array.from({ length: TABLE_MAX_COLS }, () => '')]);
  assert.equal(applyColDelta(full, 1), null);
});

test('moveColumn moves cells and per-column arrays together', () => {
  const g = grid([['a', 'b', 'c']], { columnWidths: [1, 2, 3].map((n) => n * 100) });
  const p = moveColumn(g, 0, 2);
  assert.deepEqual(p.rows[0], ['b', 'c', 'a']);
  assert.deepEqual(p.column_widths, [200, 300, 100]);
  assert.equal(moveColumn(g, 1, 1), null);
});

test('moveRow moves rows and row colors together', () => {
  const g = grid([['1'], ['2'], ['3']], { rowColors: ['r1', 'r2', 'r3'] });
  const p = moveRow(g, 2, 0);
  assert.deepEqual(p.rows.map((r) => r[0]), ['3', '1', '2']);
  assert.deepEqual(p.row_colors, ['r3', 'r1', 'r2']);
});

test('column width clamping and compensation keep total', () => {
  assert.equal(clampColumnWidth(10), TABLE_MIN_COL_WIDTH_PX);
  assert.deepEqual(withColumnWidth([100, 100], 0, 250), [250, 100]);
  const next = withCompensatedWidths([200, 200, 200], 0, 150);
  assert.equal(next[0] + next[1], 400);
  assert.deepEqual(next, [336, 64, 200]);
  assert.ok(next[1] >= TABLE_MIN_COL_WIDTH_PX);
  const last = withCompensatedWidths([200, 200], 1, 50);
  assert.deepEqual(last, [200, 250]);
});

test('travelToSteps truncates with hysteresis toward zero', () => {
  assert.equal(travelToSteps(10, 40), 0);
  assert.equal(travelToSteps(30, 40), 1);
  assert.equal(travelToSteps(-30, 40), -1);
  assert.equal(travelToSteps(81, 40), 2);
  assert.equal(travelToSteps(50, 0), 0);
});

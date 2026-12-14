import assert from 'node:assert/strict';
import test from 'node:test';

import {
  computeReorderTargetIndex,
  computeTableGeometryFromRects,
  hitTestAxisRange,
} from '../../src/table/table-geometry.ts';

test('computeTableGeometryFromRects computes scroll-adjusted column and row ranges', () => {
  const geo = computeTableGeometryFromRects({
    blockRect: { left: 100, top: 200, width: 720, height: 150 },
    scrollRect: { left: 84, top: 184, width: 736, height: 150 },
    scrollLeft: 40,
    scrollTop: 0,
    tableRect: { left: 60, top: 200, width: 900, height: 120 },
    firstRowCellRects: [
      { left: 60, top: 200, width: 300, height: 40 },
      { left: 360, top: 200, width: 300, height: 40 },
      { left: 660, top: 200, width: 300, height: 40 },
    ],
    rowRects: [
      { left: 60, top: 200, width: 900, height: 40 },
      { left: 60, top: 240, width: 900, height: 40 },
      { left: 60, top: 280, width: 900, height: 40 },
    ],
  });

  // originX = 84 - 40 = 44; tableLeft = 60 - 44 = 16
  assert.equal(geo.tableLeft, 16);
  assert.equal(geo.tableTop, 16);
  assert.equal(geo.tableWidth, 900);
  assert.equal(geo.tableHeight, 120);
  assert.equal(geo.visibleTableWidth, 720);
  assert.deepEqual(
    geo.cols.map((c) => [c.index, c.start, c.size, c.end]),
    [
      [0, 16, 300, 316],
      [1, 316, 300, 616],
      [2, 616, 300, 916],
    ],
  );
  assert.deepEqual(
    geo.rows.map((r) => [r.index, r.start, r.size, r.end]),
    [
      [0, 16, 40, 56],
      [1, 56, 40, 96],
      [2, 96, 40, 136],
    ],
  );
});

test('hitTestAxisRange and computeReorderTargetIndex resolve coordinates accurately', () => {
  const ranges = [
    { index: 0, start: 0, size: 100, end: 100 },
    { index: 1, start: 100, size: 100, end: 200 },
    { index: 2, start: 200, size: 100, end: 300 },
  ];
  assert.equal(hitTestAxisRange(ranges, 50), 0);
  assert.equal(hitTestAxisRange(ranges, 250), 2);
  assert.equal(hitTestAxisRange(ranges, 350), -1);

  assert.deepEqual(computeReorderTargetIndex(ranges, 20), { targetIndex: 0, linePos: 0 });
  assert.deepEqual(computeReorderTargetIndex(ranges, 120), { targetIndex: 1, linePos: 100 });
  assert.deepEqual(computeReorderTargetIndex(ranges, 280), { targetIndex: 2, linePos: 300 });
});

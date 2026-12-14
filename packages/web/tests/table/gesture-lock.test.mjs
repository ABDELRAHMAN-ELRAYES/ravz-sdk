import assert from 'node:assert/strict';
import test from 'node:test';

import { createRafScheduler } from '../../src/table/gesture-lock.ts';

test('createRafScheduler coalesces rapid writes to the latest callback per frame', () => {
  const queued = [];
  const cancelled = [];
  const sched = createRafScheduler(
    (cb) => {
      queued.push(cb);
      return queued.length;
    },
    (id) => cancelled.push(id),
  );

  const calls = [];
  sched.schedule(() => calls.push('first'));
  sched.schedule(() => calls.push('second'));
  sched.schedule(() => calls.push('third'));
  assert.equal(queued.length, 1, 'only one rAF frame scheduled');

  queued[0](16);
  assert.deepEqual(calls, ['third'], 'only latest write runs in frame');

  sched.schedule(() => calls.push('cancelled'));
  sched.cancel();
  assert.deepEqual(cancelled, [2]);
  assert.deepEqual(calls, ['third']);
});

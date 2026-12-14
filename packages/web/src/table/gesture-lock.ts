/**
 * Shared Table Pointer Gesture Lock & rAF Write Coalescer (`@ravz/web/src/table/gesture-lock.ts`).
 *
 * Guarantees every table drag gesture (column resize, row/col pull-extend, axis reorder):
 * - Captures the pointer so fast drags outside the table never drop.
 * - Blocks native HTML5 `dragstart` so browser button-dragging cannot hijack `pointerup`.
 * - Listens on `window` for `pointerup`, `pointercancel`, and `blur` so gestures never freeze/stick.
 * - Locks document cursor & disables text selection for the duration of the drag.
 * - Batches DOM writes to at most one `requestAnimationFrame` callback per frame.
 * - Sets `data-ravz-table-gesture="active"` on the inner table so engine patches and overlay
 *   observers never tear down or thrash live preview DOM mid-drag.
 */

export interface RafScheduler {
  schedule(fn: () => void): void;
  cancel(): void;
}

/** Coalesces rapid pointermove callbacks to at most one execution per animation frame. */
export function createRafScheduler(
  requestFrame: (cb: FrameRequestCallback) => number = (cb) =>
    typeof requestAnimationFrame === 'function' ? requestAnimationFrame(cb) : Number(setTimeout(() => cb(Date.now()), 16)),
  cancelFrame: (id: number) => void = (id) => {
    if (typeof cancelAnimationFrame === 'function') cancelAnimationFrame(id);
    else clearTimeout(id);
  },
): RafScheduler {
  let frameId: number | null = null;
  let pending: (() => void) | null = null;

  return {
    schedule(fn: () => void): void {
      pending = fn;
      if (frameId !== null) return;
      frameId = requestFrame(() => {
        frameId = null;
        const run = pending;
        pending = null;
        run?.();
      });
    },
    cancel(): void {
      pending = null;
      if (frameId !== null) {
        cancelFrame(frameId);
        frameId = null;
      }
    },
  };
}

export interface TableGestureOptions {
  readonly doc: Document;
  readonly tableBlockEl: HTMLElement;
  readonly captureEl: HTMLElement;
  readonly pointerId: number;
  readonly cursor: 'col-resize' | 'row-resize' | 'grabbing' | 'ew-resize' | 'ns-resize';
  readonly onMove: (ev: PointerEvent) => void;
  readonly onCommit: () => void;
  readonly onCancel: () => void;
  readonly onCleanup?: (() => void) | undefined;
}

/**
 * Starts a tracked pointer gesture with pointer capture, cursor lock, Escape/pointercancel/blur
 * rollback, and `data-ravz-table-gesture="active"` deferral. Returns a manual `abort()` handle.
 */
export function startTableGesture(opts: TableGestureOptions): () => void {
  const { doc, tableBlockEl, captureEl, pointerId, cursor } = opts;
  const win = doc.defaultView;
  const body = doc.body;
  const prevBodyCursor = body?.style.cursor ?? '';
  const prevUserSelect = body?.style.userSelect ?? '';
  const scheduler = createRafScheduler();

  const gestureHost =
    (tableBlockEl.querySelector('[data-ravz-table-inner="true"]') as HTMLElement | null) ?? tableBlockEl;
  let ended = false;
  gestureHost.setAttribute('data-ravz-table-gesture', 'active');
  if (body) {
    body.style.cursor = cursor;
    body.style.userSelect = 'none';
  }
  try {
    captureEl.setPointerCapture?.(pointerId);
  } catch {
    // Synthetic events in tests may not have an active pointerId.
  }

  const teardown = (): void => {
    if (ended) return;
    ended = true;
    scheduler.cancel();
    doc.removeEventListener('pointermove', handleMove);
    doc.removeEventListener('pointerup', handleUp);
    doc.removeEventListener('pointercancel', handleCancel);
    doc.removeEventListener('dragstart', handleDragStart, true);
    doc.removeEventListener('keydown', handleKeyDown, true);
    win?.removeEventListener('pointerup', handleUp);
    win?.removeEventListener('pointercancel', handleCancel);
    win?.removeEventListener('blur', handleCancel);
    try {
      if (captureEl.hasPointerCapture?.(pointerId)) {
        captureEl.releasePointerCapture(pointerId);
      }
    } catch {
      // Ignore already-released capture.
    }
    if (body) {
      body.style.cursor = prevBodyCursor;
      body.style.userSelect = prevUserSelect;
    }
    gestureHost.removeAttribute('data-ravz-table-gesture');
    opts.onCleanup?.();
  };

  const handleMove = (ev: PointerEvent): void => {
    if (ended) return;
    // Safety net: if mouse button was released outside viewport without pointerup, commit cleanly
    if (ev.pointerType === 'mouse' && ev.buttons === 0) {
      teardown();
      opts.onCommit();
      return;
    }
    scheduler.schedule(() => {
      if (!ended) opts.onMove(ev);
    });
  };

  const handleUp = (): void => {
    if (ended) return;
    teardown();
    opts.onCommit();
  };

  const handleCancel = (): void => {
    if (ended) return;
    teardown();
    opts.onCancel();
  };

  const handleDragStart = (ev: DragEvent): void => {
    ev.preventDefault();
  };

  const handleKeyDown = (ev: KeyboardEvent): void => {
    if (ended || ev.key !== 'Escape') return;
    ev.preventDefault();
    ev.stopPropagation();
    teardown();
    opts.onCancel();
  };

  doc.addEventListener('pointermove', handleMove);
  doc.addEventListener('pointerup', handleUp);
  doc.addEventListener('pointercancel', handleCancel);
  doc.addEventListener('dragstart', handleDragStart, true);
  doc.addEventListener('keydown', handleKeyDown, true);
  win?.addEventListener('pointerup', handleUp);
  win?.addEventListener('pointercancel', handleCancel);
  win?.addEventListener('blur', handleCancel);

  return () => {
    if (ended) return;
    teardown();
    opts.onCancel();
  };
}

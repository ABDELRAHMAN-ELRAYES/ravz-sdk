/**
 * Opt-in Performance Marks & Content-Free Telemetry Sink (`@ravz/web/src/telemetry/marks.ts`, §16.4).
 *
 * Strictly OFF by default: when `sink` and `enablePerformanceMarks` are omitted, zero `performance.mark`
 * calls occur and overhead is a single predictable boolean branch. Never includes document text.
 */

/** @public */
export type TelemetrySpanName =
  | 'ravz:surface:mount'
  | 'ravz:renderer:patch'
  | 'ravz:renderer:reset'
  | 'ravz:selection:sync'
  | 'ravz:input:intent'
  | 'ravz:composition:commit';

/** @public */
export interface TelemetryEntry {
  readonly name: TelemetrySpanName;
  readonly durationMs: number;
  readonly epoch?: string | undefined;
  readonly opCount?: number | undefined;
}

/** @public */
export type TelemetrySink = (entry: TelemetryEntry) => void;

/** @public */
export interface TelemetryOptions {
  readonly enabled?: boolean | undefined;
  readonly emitPerformanceMarks?: boolean | undefined;
  readonly sink?: TelemetrySink | undefined;
}

export interface TelemetryRecorder {
  readonly isEnabled: boolean;
  measureSync<T>(
    name: TelemetrySpanName,
    fn: () => T,
    meta?: { readonly epoch?: string; readonly opCount?: number },
  ): T;
}

const NOOP_RECORDER: TelemetryRecorder = Object.freeze({
  isEnabled: false,
  measureSync<T>(_name: TelemetrySpanName, fn: () => T): T {
    return fn();
  },
});

export function createTelemetryRecorder(options?: TelemetryOptions): TelemetryRecorder {
  const active = Boolean(options?.enabled && (options.emitPerformanceMarks || options.sink));
  if (!active) {
    return NOOP_RECORDER;
  }
  const emitMarks = Boolean(options?.emitPerformanceMarks);
  const sink = options?.sink;
  const perf = typeof performance !== 'undefined' ? performance : null;

  return {
    isEnabled: true,
    measureSync<T>(
      name: TelemetrySpanName,
      fn: () => T,
      meta?: { readonly epoch?: string; readonly opCount?: number },
    ): T {
      const startMark = `${name}:start`;
      const endMark = `${name}:end`;
      const t0 = perf ? perf.now() : 0;
      if (emitMarks && perf && typeof perf.mark === 'function') {
        perf.mark(startMark);
      }
      try {
        return fn();
      } finally {
        const t1 = perf ? perf.now() : 0;
        if (emitMarks && perf && typeof perf.mark === 'function' && typeof perf.measure === 'function') {
          perf.mark(endMark);
          try {
            perf.measure(name, startMark, endMark);
          } catch {
            // Ignore browser performance buffer errors
          }
        }
        if (sink) {
          sink({
            name,
            durationMs: Math.max(0, t1 - t0),
            epoch: meta?.epoch,
            opCount: meta?.opCount,
          });
        }
      }
    },
  };
}

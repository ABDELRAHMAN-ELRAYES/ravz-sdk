/** Zero-dependency mobile typing-to-render and scroll frame-rate profiler for Perfetto / Instruments runs (`PERF-002`, `PERF-004`). */

export interface KeystrokeTraceSample {
  readonly dispatchAtMs: number;
  readonly visibleAtMs: number;
  readonly affectedBlockCount: number;
}

export interface ScrollFrameSample {
  readonly frameDurationMs: number;
}

export interface DeviceProfileReport {
  readonly deviceModel: string;
  readonly osVersion: string;
  readonly platform: 'android' | 'ios';
  readonly buildMode: 'release-hermes';
  readonly blockScale: number;
  readonly keystrokeCount: number;
  readonly typingToRenderP50Ms: number;
  readonly typingToRenderP95Ms: number;
  readonly typingToRenderP99Ms: number;
  readonly unaffectedBlockRerenders: number;
  readonly scrollFrameCount: number;
  readonly estimatedFps: number;
  readonly dropped60FpsFrames: number;
  readonly perf002Pass: boolean;
  readonly perf003Pass: boolean;
  readonly perf004Pass: boolean;
}

function percentile(sorted: readonly number[], p: number): number {
  if (sorted.length === 0) return 0;
  const idx = Math.min(sorted.length - 1, Math.round((sorted.length - 1) * p));
  return sorted[idx] ?? 0;
}

/** Collects keystroke latency and frame duration samples on real mobile devices without third-party SDKs. */
export class MobilePerfProfiler {
  private readonly keystrokes: KeystrokeTraceSample[] = [];
  private readonly frames: ScrollFrameSample[] = [];
  private unaffectedRerenders = 0;

  recordKeystroke(sample: KeystrokeTraceSample): void {
    this.keystrokes.push(sample);
    if (sample.affectedBlockCount > 1) {
      this.unaffectedRerenders += sample.affectedBlockCount - 1;
    }
  }

  recordFrame(frameDurationMs: number): void {
    this.frames.push({ frameDurationMs });
  }

  summarize(meta: {
    readonly deviceModel: string;
    readonly osVersion: string;
    readonly platform: 'android' | 'ios';
    readonly blockScale: number;
  }): DeviceProfileReport {
    const latencies = this.keystrokes
      .map((k) => Math.max(0, k.visibleAtMs - k.dispatchAtMs))
      .sort((a, b) => a - b);

    const p50 = percentile(latencies, 0.5);
    const p95 = percentile(latencies, 0.95);
    const p99 = percentile(latencies, 0.99);

    const totalFrameMs = this.frames.reduce((acc, f) => acc + f.frameDurationMs, 0);
    const avgFrameMs = this.frames.length > 0 ? totalFrameMs / this.frames.length : 0;
    const estimatedFps = avgFrameMs > 0 ? Math.min(120, 1000 / avgFrameMs) : 0;
    const dropped60 = this.frames.filter((f) => f.frameDurationMs > 16.67).length;

    return {
      deviceModel: meta.deviceModel,
      osVersion: meta.osVersion,
      platform: meta.platform,
      buildMode: 'release-hermes',
      blockScale: meta.blockScale,
      keystrokeCount: latencies.length,
      typingToRenderP50Ms: Number(p50.toFixed(2)),
      typingToRenderP95Ms: Number(p95.toFixed(2)),
      typingToRenderP99Ms: Number(p99.toFixed(2)),
      unaffectedBlockRerenders: this.unaffectedRerenders,
      scrollFrameCount: this.frames.length,
      estimatedFps: Number(estimatedFps.toFixed(1)),
      dropped60FpsFrames: dropped60,
      perf002Pass: latencies.length > 0 && p95 < 50,
      perf003Pass: this.unaffectedRerenders === 0,
      perf004Pass: this.frames.length > 0 && estimatedFps >= 55,
    };
  }
}

import { RavzSdkError } from '../types/wire';

/**
 * Wraps synchronous custom renderer evaluation with deterministic fault isolation
 * (`RND-CUSTOM-RENDER-FAILED`), guaranteeing a failing extension cannot abort sibling rendering.
 */
export function renderWithFaultIsolation<T>(
  blockId: string,
  blockType: string,
  renderFn: () => T,
  onError?: ((blockId: string, error: RavzSdkError) => void) | undefined,
): { readonly ok: true; readonly value: T } | { readonly ok: false; readonly error: RavzSdkError } {
  try {
    return { ok: true, value: renderFn() };
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    const wrapped = new RavzSdkError(
      'RND-CUSTOM-RENDER-FAILED',
      `Custom renderer for '${blockType}' (${blockId}) threw: ${msg}`,
    );
    onError?.(blockId, wrapped);
    return { ok: false, error: wrapped };
  }
}

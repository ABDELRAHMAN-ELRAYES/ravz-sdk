/**
 * Honest IME composition simulation helpers for automated browser tests (`§7.3`, `§17.4`).
 *
 * Every helper explicitly tags its result with `evidence: 'simulated'` so automated runs are
 * never misreported as real OS input-method execution.
 */

export interface SimulatedCompositionReport {
  readonly evidence: 'simulated';
  readonly mechanism: 'cdp' | 'synthetic-dom-events';
  readonly finalText: string;
}

export function dispatchSyntheticCompositionSequence(
  target: Element,
  steps: readonly string[],
  finalText: string,
): SimulatedCompositionReport {
  const doc = target.ownerDocument;
  const view = doc.defaultView ?? undefined;
  const CompEv = (view as unknown as { CompositionEvent?: typeof CompositionEvent })?.CompositionEvent ?? CompositionEvent;
  const InpEv = (view as unknown as { InputEvent?: typeof InputEvent })?.InputEvent ?? InputEvent;

  target.dispatchEvent(new CompEv('compositionstart', { bubbles: true, cancelable: true, data: '' }));

  for (const stepText of steps) {
    target.dispatchEvent(
      new CompEv('compositionupdate', { bubbles: true, cancelable: false, data: stepText }),
    );
    target.dispatchEvent(
      new InpEv('beforeinput', {
        bubbles: true,
        cancelable: false,
        inputType: 'insertCompositionText',
        data: stepText,
        isComposing: true,
      }),
    );
    target.dispatchEvent(
      new InpEv('input', {
        bubbles: true,
        cancelable: false,
        inputType: 'insertCompositionText',
        data: stepText,
        isComposing: true,
      }),
    );
  }

  target.dispatchEvent(
    new CompEv('compositionend', { bubbles: true, cancelable: false, data: finalText }),
  );

  return {
    evidence: 'simulated',
    mechanism: 'synthetic-dom-events',
    finalText,
  };
}

"use client";

/**
 * Outer-Owner Error Boundaries, Loading Shell, and Typed Error Fallbacks
 * (`@ravz/react-kit/src/shell/boundaries.ts`, §11.5, §11.6, ADR-K06).
 *
 * Engine lifetime is owned OUTSIDE every boundary so a chrome crash never destroys
 * the engine instance, document, or pending edits.
 */

import {
  Component,
  createElement,
  type ErrorInfo,
  type ReactElement,
  type ReactNode,
} from 'react';
import { RavzError } from '@ravz/react';
import { KitIcon } from '../icons/icons';
import type { KitMessages } from '../i18n/messages';
import type { PartClassNames } from '../styles/parts';

/** @public */
export interface ShellState {
  readonly status: 'loading' | 'error';
  readonly error?: RavzError | null | undefined;
  readonly retry?: (() => void) | undefined;
}

/** @public */
export function DefaultLoadingFallback(props: {
  readonly messages: KitMessages;
  readonly className?: string | undefined;
}): ReactElement {
  return createElement(
    'div',
    {
      role: 'status',
      'aria-live': 'polite',
      'aria-busy': true,
      className: props.className,
      'data-ravz-part': 'loading',
    },
    props.messages['editor.loading'],
  );
}

/** @public */
export function DefaultErrorFallback(props: {
  readonly error: RavzError;
  readonly messages: KitMessages;
  readonly onRetry?: (() => void) | undefined;
  readonly className?: string | undefined;
}): ReactElement {
  const { error, messages, onRetry, className } = props;
  const isWasmOrCsp =
    /wasm|webassembly|csp|compile|instantiate/i.test(error.message) ||
    error.code === 'INTERNAL_PANIC';

  return createElement(
    'div',
    {
      role: 'alert',
      className,
      'data-ravz-part': 'error',
      'data-ravz-error-code': error.code,
    },
    createElement(
      'div',
      null,
      createElement(KitIcon, { name: 'warning', size: 18 }),
      ' ',
      createElement('strong', null, messages['editor.errorTitle']),
      ` (${error.code})`,
    ),
    createElement('p', null, error.message),
    isWasmOrCsp ? createElement('p', null, messages['editor.errorCspHint']) : null,
    onRetry
      ? createElement(
          'button',
          {
            type: 'button',
            'data-ravz-button-variant': 'primary',
            onClick: onRetry,
          },
          messages['editor.errorRetry'],
        )
      : null,
  );
}

interface ShellBoundaryProps {
  readonly messages: KitMessages;
  readonly fallback?: ReactNode | ((state: ShellState) => ReactNode) | undefined;
  readonly classNames?: PartClassNames | undefined;
  readonly onError?: ((err: RavzError) => void) | undefined;
  readonly children?: ReactNode | undefined;
}

interface ShellBoundaryState {
  readonly error: RavzError | null;
}

export class ShellErrorBoundary extends Component<ShellBoundaryProps, ShellBoundaryState> {
  constructor(props: ShellBoundaryProps) {
    super(props);
    this.state = { error: null };
  }

  static getDerivedStateFromError(error: unknown): ShellBoundaryState {
    const ravzErr =
      error instanceof RavzError
        ? error
        : new RavzError(
            'RND-CUSTOM-RENDER-FAILED',
            'internal',
            error instanceof Error ? error.message : String(error),
          );
    return { error: ravzErr };
  }

  componentDidCatch(error: unknown, _info: ErrorInfo): void {
    const ravzErr =
      error instanceof RavzError
        ? error
        : new RavzError(
            'RND-CUSTOM-RENDER-FAILED',
            'internal',
            error instanceof Error ? error.message : String(error),
          );
    this.props.onError?.(ravzErr);
  }

  render(): ReactNode {
    if (this.state.error) {
      const retry = (): void => this.setState({ error: null });
      if (typeof this.props.fallback === 'function') {
        return this.props.fallback({ status: 'error', error: this.state.error, retry });
      }
      if (this.props.fallback !== undefined) {
        return this.props.fallback;
      }
      return createElement(DefaultErrorFallback, {
        error: this.state.error,
        messages: this.props.messages,
        onRetry: retry,
        className: this.props.classNames?.error,
      });
    }
    return this.props.children ?? null;
  }
}

interface ChromeSurfaceBoundaryProps {
  readonly surfaceName: string;
  readonly fallbackText?: string | undefined;
  readonly showFallback?: boolean | undefined;
  readonly onError?: ((err: RavzError) => void) | undefined;
  readonly children?: ReactNode | undefined;
}

interface ChromeSurfaceBoundaryState {
  readonly faulted: boolean;
}

/**
 * Per-surface error boundary (`§11.6`). A throwing chrome surface never discards
 * the engine instance, document, or editable content.
 */
export class ChromeSurfaceBoundary extends Component<
  ChromeSurfaceBoundaryProps,
  ChromeSurfaceBoundaryState
> {
  constructor(props: ChromeSurfaceBoundaryProps) {
    super(props);
    this.state = { faulted: false };
  }

  static getDerivedStateFromError(): ChromeSurfaceBoundaryState {
    return { faulted: true };
  }

  componentDidCatch(error: unknown, _info: ErrorInfo): void {
    const ravzErr =
      error instanceof RavzError
        ? error
        : new RavzError(
            'RND-CUSTOM-RENDER-FAILED',
            'internal',
            `Chrome surface '${this.props.surfaceName}' failed: ${error instanceof Error ? error.message : String(error)}`,
          );
    this.props.onError?.(ravzErr);
  }

  render(): ReactNode {
    if (this.state.faulted) {
      if (!this.props.showFallback) return null;
      return createElement(
        'div',
        { role: 'note', 'data-ravz-part': 'error', 'data-ravz-surface-fault': this.props.surfaceName },
        this.props.fallbackText ?? `${this.props.surfaceName} unavailable`,
        ' ',
        createElement(
          'button',
          {
            type: 'button',
            'data-ravz-part': 'toolbar-button',
            onClick: () => this.setState({ faulted: false }),
          },
          'Retry',
        ),
      );
    }
    return this.props.children ?? null;
  }
}

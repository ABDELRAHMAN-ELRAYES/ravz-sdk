import { Component } from 'react';
import type { ReactNode } from 'react';
import { RavzSdkError } from '../types/wire';

export { renderWithFaultIsolation } from './faultIsolation';

export interface BlockErrorBoundaryProps {
  readonly blockId: string;
  readonly blockType: string;
  readonly onError?: ((blockId: string, error: Error) => void) | undefined;
  readonly fallback?: ReactNode | undefined;
  readonly children?: ReactNode | undefined;
}

interface BlockErrorBoundaryState {
  readonly hasError: boolean;
  readonly message: string;
}

export class BlockErrorBoundary extends Component<
  BlockErrorBoundaryProps,
  BlockErrorBoundaryState
> {
  constructor(props: BlockErrorBoundaryProps) {
    super(props);
    this.state = { hasError: false, message: '' };
  }

  static getDerivedStateFromError(error: Error): BlockErrorBoundaryState {
    return { hasError: true, message: error.message };
  }

  componentDidCatch(error: Error): void {
    const wrapped = new RavzSdkError(
      'RND-CUSTOM-RENDER-FAILED',
      `Custom renderer for '${this.props.blockType}' (${this.props.blockId}) threw: ${error.message}`,
    );
    this.props.onError?.(this.props.blockId, wrapped);
  }

  render(): ReactNode {
    if (this.state.hasError) {
      if (this.props.fallback !== undefined) {
        return this.props.fallback;
      }
      return (
        <div
          role="alert"
          aria-label={`Failed to render block ${this.props.blockType}`}
          style={{
            padding: '10px 12px',
            borderRadius: 6,
            border: '1px solid rgba(220, 38, 38, 0.35)',
            backgroundColor: 'rgba(254, 242, 242, 0.7)',
            color: '#991B1B',
            fontSize: 13,
          }}
        >
          <strong>Block render error ({this.props.blockType}):</strong> {this.state.message}
        </div>
      );
    }
    return this.props.children;
  }
}

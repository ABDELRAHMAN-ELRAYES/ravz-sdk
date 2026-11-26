import { Component } from 'react';
import type { ReactNode } from 'react';
import { Text, View } from 'react-native';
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

/**
 * Per-block isolation boundary (`RND-002`, `RND-CUSTOM-RENDER-FAILED`, `ADR-R08`, `ADR-X06`):
 * prevents a single faulty block or inline renderer from crashing sibling blocks or losing canonical Rust state.
 */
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
        <View
          accessible
          accessibilityRole="summary"
          accessibilityLabel={`Failed to render block ${this.props.blockType}`}
          style={{
            padding: 10,
            borderRadius: 6,
            borderWidth: 1,
            borderColor: '#DC2626',
            backgroundColor: '#FEF2F2',
          }}
        >
          <Text style={{ color: '#991B1B', fontSize: 13, fontWeight: '600' }}>
            Block render error ({this.props.blockType})
          </Text>
          <Text style={{ color: '#7F1D1D', fontSize: 12 }}>{this.state.message}</Text>
        </View>
      );
    }
    return this.props.children;
  }
}

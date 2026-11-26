import type { BlockIdString, CommandInput, ToolbarSnapshot } from './wire';

export type VirtualizationMode = 'auto' | 'tier1' | 'windowed';

export interface ToolbarItemSpec {
  readonly id: string;
  readonly label: string;
  readonly accessibilityLabel?: string | undefined;
  readonly command: CommandInput;
  readonly isActive?: ((toolbar: ToolbarSnapshot) => boolean) | undefined;
  readonly isDisabled?: ((toolbar: ToolbarSnapshot) => boolean) | undefined;
}

export interface BlockActionItem {
  readonly id: string;
  readonly label: string;
  readonly danger?: boolean | undefined;
  readonly createCommand: (blockId: BlockIdString) => CommandInput;
}

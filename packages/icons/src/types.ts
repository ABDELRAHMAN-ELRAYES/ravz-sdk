import type { ComponentType, RefAttributes, SVGProps } from 'react';

/** @public */
export interface RavzIconProps extends Omit<SVGProps<SVGSVGElement>, 'children'> {
  /** Pixel width and height of the square icon (default: 18). */
  readonly size?: number | string | undefined;
  /** Accessible title; when omitted the icon is decorative (`aria-hidden="true"`). */
  readonly title?: string | undefined;
  /** Whether the icon mirrors horizontally in RTL layouts. */
  readonly mirrorInRtl?: boolean | undefined;
}

/** @public */
export type RavzIconComponent = ComponentType<RavzIconProps & RefAttributes<SVGSVGElement>>;

/**
 * Validated safe path-data representation accepted from extensions (`§8.3`).
 * Never accepts arbitrary SVG/HTML markup.
 * @public
 */
export interface SafeIconPathSpec {
  readonly viewBox: string;
  readonly paths: readonly string[];
  readonly mirrorInRtl?: boolean | undefined;
}

declare module 'react' {
  export type Key = string | number;
  export interface ReactElement<P = unknown> {
    readonly type: unknown;
    readonly props: P;
    readonly key: Key | null;
  }
  export type ReactNode = ReactElement | string | number | boolean | null | undefined | Iterable<ReactNode>;
  export interface MutableRefObject<T> {
    current: T;
  }
  export interface RefObject<T> {
    readonly current: T | null;
  }
  export type RefCallback<T> = (instance: T | null) => void;
  export type Ref<T> = RefCallback<T> | RefObject<T> | MutableRefObject<T | null> | null | undefined;
  export type ForwardedRef<T> = RefCallback<T> | MutableRefObject<T | null> | null;
  export interface RefAttributes<T> {
    ref?: Ref<T> | undefined;
    key?: Key | null | undefined;
  }
  export interface SVGProps<T = SVGSVGElement> {
    id?: string | undefined;
    className?: string | undefined;
    style?: Record<string, string | number | undefined> | undefined;
    role?: string | undefined;
    width?: number | string | undefined;
    height?: number | string | undefined;
    viewBox?: string | undefined;
    fill?: string | undefined;
    stroke?: string | undefined;
    strokeWidth?: number | string | undefined;
    strokeLinecap?: 'inherit' | 'butt' | 'round' | 'square' | undefined;
    strokeLinejoin?: 'inherit' | 'miter' | 'round' | 'bevel' | undefined;
    focusable?: boolean | 'true' | 'false' | 'auto' | undefined;
    'aria-hidden'?: boolean | 'true' | 'false' | undefined;
    'aria-label'?: string | undefined;
    children?: ReactNode | undefined;
    [dataAttr: `data-${string}`]: string | number | boolean | undefined;
  }
  export interface ForwardRefExoticComponent<P> {
    (props: P): ReactElement | null;
    displayName?: string | undefined;
  }
  export type ComponentType<P = Record<string, never>> =
    | ((props: P) => ReactElement | null)
    | ForwardRefExoticComponent<P>;
  export function createElement(
    type: unknown,
    props?: Record<string, unknown> | null,
    ...children: ReactNode[]
  ): ReactElement;
  export function forwardRef<T, P = Record<string, never>>(
    render: (props: P, ref: ForwardedRef<T>) => ReactElement | null,
  ): ForwardRefExoticComponent<P & RefAttributes<T>>;
}

declare module 'react' {
  export type Key = string | number;

  export interface ReactElement<P = any> {
    readonly type: any;
    readonly props: P;
    readonly key: Key | null;
  }

  export type ReactNode =
    | ReactElement
    | string
    | number
    | boolean
    | null
    | undefined
    | Iterable<ReactNode>;

  export interface CSSProperties {
    [key: string]: string | number | undefined;
  }

  export interface MutableRefObject<T> {
    current: T;
  }

  export interface RefObject<T> {
    readonly current: T | null;
  }

  export type RefCallback<T> = (instance: T | null) => void;
  export type Ref<T> = RefCallback<T> | RefObject<T> | MutableRefObject<T | null> | null | undefined;
  export type ForwardedRef<T> = RefCallback<T> | MutableRefObject<T | null> | null;

  export interface SyntheticEvent<T = Element, E = Event> {
    readonly nativeEvent: E;
    readonly currentTarget: T;
    readonly target: EventTarget;
    readonly defaultPrevented: boolean;
    preventDefault(): void;
    stopPropagation(): void;
  }

  export interface MouseEvent<T = Element> extends SyntheticEvent<T, globalThis.MouseEvent> {
    readonly button: number;
    readonly clientX: number;
    readonly clientY: number;
    readonly shiftKey: boolean;
    readonly metaKey: boolean;
    readonly ctrlKey: boolean;
    readonly altKey: boolean;
  }

  export interface PointerEvent<T = Element> extends MouseEvent<T> {
    readonly pointerId: number;
    readonly pointerType: string;
  }

  export interface KeyboardEvent<T = Element> extends SyntheticEvent<T, globalThis.KeyboardEvent> {
    readonly key: string;
    readonly code: string;
    readonly shiftKey: boolean;
    readonly metaKey: boolean;
    readonly ctrlKey: boolean;
    readonly altKey: boolean;
    readonly repeat: boolean;
  }

  export interface FocusEvent<T = Element> extends SyntheticEvent<T, globalThis.FocusEvent> {
    readonly relatedTarget: EventTarget | null;
  }

  export interface HTMLAttributes<T = HTMLElement> {
    id?: string | undefined;
    className?: string | undefined;
    style?: CSSProperties | undefined;
    role?: string | undefined;
    tabIndex?: number | undefined;
    title?: string | undefined;
    dir?: 'ltr' | 'rtl' | 'auto' | undefined;
    lang?: string | undefined;
    hidden?: boolean | undefined;
    children?: ReactNode | undefined;
    'aria-label'?: string | undefined;
    'aria-labelledby'?: string | undefined;
    'aria-describedby'?: string | undefined;
    'aria-orientation'?: 'horizontal' | 'vertical' | undefined;
    'aria-disabled'?: boolean | 'true' | 'false' | undefined;
    'aria-pressed'?: boolean | 'true' | 'false' | 'mixed' | undefined;
    'aria-expanded'?: boolean | 'true' | 'false' | undefined;
    'aria-haspopup'?: boolean | 'menu' | 'dialog' | 'listbox' | 'tree' | 'grid' | 'true' | 'false' | undefined;
    'aria-controls'?: string | undefined;
    'aria-checked'?: boolean | 'true' | 'false' | 'mixed' | undefined;
    'aria-selected'?: boolean | 'true' | 'false' | undefined;
    'aria-modal'?: boolean | 'true' | 'false' | undefined;
    'aria-readonly'?: boolean | 'true' | 'false' | undefined;
    'aria-required'?: boolean | 'true' | 'false' | undefined;
    'aria-invalid'?: boolean | 'true' | 'false' | undefined;
    onClick?: ((event: MouseEvent<T>) => void) | undefined;
    onMouseDown?: ((event: MouseEvent<T>) => void) | undefined;
    onMouseEnter?: ((event: MouseEvent<T>) => void) | undefined;
    onMouseLeave?: ((event: MouseEvent<T>) => void) | undefined;
    onPointerDown?: ((event: PointerEvent<T>) => void) | undefined;
    onKeyDown?: ((event: KeyboardEvent<T>) => void) | undefined;
    onKeyUp?: ((event: KeyboardEvent<T>) => void) | undefined;
    onFocus?: ((event: FocusEvent<T>) => void) | undefined;
    onBlur?: ((event: FocusEvent<T>) => void) | undefined;
    [dataAttr: `data-${string}`]: string | number | boolean | undefined;
  }

  export interface ButtonHTMLAttributes<T = HTMLButtonElement> extends HTMLAttributes<T> {
    disabled?: boolean | undefined;
    type?: 'button' | 'submit' | 'reset' | undefined;
    name?: string | undefined;
    value?: string | number | readonly string[] | undefined;
  }

  export type ComponentType<P = {}> =
    | ((props: P) => ReactNode)
    | (new (props: P) => Component<P, any>);

  export interface ForwardRefExoticComponent<P> {
    (props: P): ReactElement | null;
    displayName?: string | undefined;
  }

  export interface ErrorInfo {
    componentStack?: string | null | undefined;
  }

  export class Component<P = {}, S = {}> {
    readonly props: Readonly<P> & { readonly children?: ReactNode };
    state: S;
    constructor(props: P);
    setState(partial: Partial<S> | ((prev: S) => Partial<S>)): void;
    render(): ReactNode;
    componentDidCatch?(error: unknown, errorInfo: ErrorInfo): void;
  }

  export const Fragment: symbol;
  export const StrictMode: ComponentType<{ children?: ReactNode }>;

  export function createElement(
    type: any,
    props?: Record<string, unknown> | null,
    ...children: ReactNode[]
  ): ReactElement;

  export function cloneElement<P = Record<string, unknown>>(
    element: ReactElement<P>,
    props?: Partial<P> & Record<string, unknown>,
    ...children: ReactNode[]
  ): ReactElement<P>;

  export function isValidElement<P = Record<string, unknown>>(
    object: unknown,
  ): object is ReactElement<P>;

  export function forwardRef<T, P = {}>(
    render: (props: P, ref: ForwardedRef<T>) => ReactElement | null,
  ): ForwardRefExoticComponent<P & { ref?: Ref<T> | undefined }>;

  export function createContext<T>(defaultValue: T): {
    Provider: ComponentType<{ value: T; children?: ReactNode }>;
    Consumer: ComponentType<{ children: (value: T) => ReactNode }>;
    displayName?: string | undefined;
  };

  export function useContext<T>(context: { Provider: ComponentType<{ value: T; children?: ReactNode }> }): T;
  export function useState<S>(initialState: S | (() => S)): [S, (value: S | ((prev: S) => S)) => void];
  export function useRef<T>(initialValue: T): MutableRefObject<T>;
  export function useRef<T>(initialValue: T | null): RefObject<T>;
  export function useRef<T = undefined>(): MutableRefObject<T | undefined>;
  export function useEffect(effect: () => void | (() => void), deps?: readonly unknown[]): void;
  export function useLayoutEffect(effect: () => void | (() => void), deps?: readonly unknown[]): void;
  export function useMemo<T>(factory: () => T, deps: readonly unknown[]): T;
  export function useCallback<T extends (...args: any[]) => any>(callback: T, deps: readonly unknown[]): T;
  export function useId(): string;
  export function useSyncExternalStore<Snapshot>(
    subscribe: (onStoreChange: () => void) => () => void,
    getSnapshot: () => Snapshot,
    getServerSnapshot?: () => Snapshot,
  ): Snapshot;
}

declare module 'react-dom' {
  import type { Key, ReactElement, ReactNode } from 'react';
  export function createPortal(
    children: ReactNode,
    container: Element | DocumentFragment,
    key?: Key | null,
  ): ReactElement;
  export function flushSync<R>(fn: () => R): R;
}

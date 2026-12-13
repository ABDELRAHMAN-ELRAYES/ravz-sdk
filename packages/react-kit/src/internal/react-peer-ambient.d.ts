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
  export interface RefAttributes<T> {
    ref?: Ref<T> | undefined;
    key?: Key | null | undefined;
  }
  export interface ErrorInfo {
    readonly componentStack?: string | null | undefined;
  }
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
  export interface DragEvent<T = Element> extends MouseEvent<T> {
    readonly dataTransfer: DataTransfer;
  }
  export interface ChangeEvent<T = Element> extends SyntheticEvent<T, Event> {
    readonly target: EventTarget & T;
  }
  export interface FormEvent<T = Element> extends SyntheticEvent<T, Event> {}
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
    draggable?: boolean | 'true' | 'false' | undefined;
    children?: ReactNode | undefined;
    'aria-label'?: string | undefined;
    'aria-labelledby'?: string | undefined;
    'aria-describedby'?: string | undefined;
    'aria-orientation'?: 'horizontal' | 'vertical' | undefined;
    'aria-disabled'?: boolean | 'true' | 'false' | undefined;
    'aria-pressed'?: boolean | 'true' | 'false' | 'mixed' | undefined;
    'aria-expanded'?: boolean | 'true' | 'false' | undefined;
    'aria-haspopup'?: boolean | 'menu' | 'listbox' | 'dialog' | 'tree' | 'grid' | 'true' | 'false' | undefined;
    'aria-controls'?: string | undefined;
    'aria-activedescendant'?: string | undefined;
    'aria-checked'?: boolean | 'true' | 'false' | 'mixed' | undefined;
    'aria-selected'?: boolean | 'true' | 'false' | undefined;
    'aria-busy'?: boolean | 'true' | 'false' | undefined;
    'aria-live'?: 'off' | 'polite' | 'assertive' | undefined;
    'aria-atomic'?: boolean | 'true' | 'false' | undefined;
    'aria-hidden'?: boolean | 'true' | 'false' | undefined;
    'aria-readonly'?: boolean | 'true' | 'false' | undefined;
    'aria-required'?: boolean | 'true' | 'false' | undefined;
    'aria-invalid'?: boolean | 'true' | 'false' | undefined;
    'aria-modal'?: boolean | 'true' | 'false' | undefined;
    onClick?: ((ev: MouseEvent<T>) => void) | undefined;
    onMouseDown?: ((ev: MouseEvent<T>) => void) | undefined;
    onMouseEnter?: ((ev: MouseEvent<T>) => void) | undefined;
    onMouseLeave?: ((ev: MouseEvent<T>) => void) | undefined;
    onPointerDown?: ((ev: PointerEvent<T>) => void) | undefined;
    onPointerMove?: ((ev: PointerEvent<T>) => void) | undefined;
    onPointerLeave?: ((ev: PointerEvent<T>) => void) | undefined;
    onKeyDown?: ((ev: KeyboardEvent<T>) => void) | undefined;
    onKeyUp?: ((ev: KeyboardEvent<T>) => void) | undefined;
    onFocus?: ((ev: FocusEvent<T>) => void) | undefined;
    onBlur?: ((ev: FocusEvent<T>) => void) | undefined;
    onDragStart?: ((ev: DragEvent<T>) => void) | undefined;
    onDragEnd?: ((ev: DragEvent<T>) => void) | undefined;
    [dataAttr: `data-${string}`]: string | number | boolean | undefined;
  }
  export interface ButtonHTMLAttributes<T = HTMLButtonElement> extends HTMLAttributes<T> {
    type?: 'button' | 'submit' | 'reset' | undefined;
    disabled?: boolean | undefined;
    name?: string | undefined;
    value?: string | number | readonly string[] | undefined;
  }
  export interface InputHTMLAttributes<T = HTMLInputElement> extends HTMLAttributes<T> {
    type?: string | undefined;
    value?: string | number | undefined;
    defaultValue?: string | number | undefined;
    placeholder?: string | undefined;
    min?: number | string | undefined;
    max?: number | string | undefined;
    required?: boolean | undefined;
    disabled?: boolean | undefined;
    autoFocus?: boolean | undefined;
    onChange?: ((ev: ChangeEvent<T>) => void) | undefined;
  }
  export interface SVGProps<T = SVGSVGElement> {
    id?: string | undefined;
    className?: string | undefined;
    style?: CSSProperties | undefined;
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
  export type ComponentType<P = any> =
    | ((props: P) => ReactNode)
    | ForwardRefExoticComponent<P>
    | (new (props: P) => Component<P, any>);
  export interface Context<T> {
    readonly Provider: ComponentType<{ readonly value: T; readonly children?: ReactNode | undefined }>;
    readonly Consumer: ComponentType<{ readonly children: (value: T) => ReactNode }>;
    displayName?: string | undefined;
  }
  export class Component<P = {}, S = {}> {
    readonly props: Readonly<P> & { readonly children?: ReactNode };
    state: S;
    constructor(props: P);
    setState(partial: Partial<S> | ((prev: S) => Partial<S>)): void;
    render(): ReactNode;
    componentDidCatch?(error: unknown, info: ErrorInfo): void;
  }
  export const Fragment: symbol;
  export const StrictMode: ComponentType<{ children?: ReactNode }>;
  export function createElement(
    type: any,
    props?: Record<string, any> | null,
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
  export function createContext<T>(defaultValue: T): Context<T>;
  export function useContext<T>(context: Context<T>): T;
  export function useState<S>(initialState: S | (() => S)): [S, (value: S | ((prev: S) => S)) => void];
  export function useEffect(effect: () => void | (() => void), deps?: readonly unknown[]): void;
  export function useLayoutEffect(effect: () => void | (() => void), deps?: readonly unknown[]): void;
  export function useMemo<T>(factory: () => T, deps: readonly unknown[]): T;
  export function useCallback<T extends (...args: any[]) => any>(callback: T, deps: readonly unknown[]): T;
  export function useRef<T>(initialValue: T): MutableRefObject<T>;
  export function useRef<T>(initialValue: T | null): RefObject<T>;
  export function useRef<T = undefined>(): MutableRefObject<T | undefined>;
  export function useId(): string;
  export function useImperativeHandle<T, R extends T>(
    ref: Ref<T> | undefined,
    init: () => R,
    deps?: readonly unknown[],
  ): void;
  export function useSyncExternalStore<Snapshot>(
    subscribe: (onStoreChange: () => void) => () => void,
    getSnapshot: () => Snapshot,
    getServerSnapshot?: () => Snapshot,
  ): Snapshot;
  export function memo<P>(component: ComponentType<P>): ComponentType<P>;
  export function forwardRef<T, P = {}>(
    render: (props: P, ref: ForwardedRef<T>) => ReactElement | null,
  ): ForwardRefExoticComponent<P & RefAttributes<T>>;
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

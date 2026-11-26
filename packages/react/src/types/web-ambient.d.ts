declare module 'react' {
  export type ReactNode =
    | string
    | number
    | boolean
    | null
    | undefined
    | Iterable<ReactNode>
    | JSX.Element;

  export interface CSSProperties {
    [key: string]: string | number | undefined;
  }

  export type ComponentType<P = object> =
    | ((props: P & { children?: ReactNode }) => ReactNode)
    | (new (props: P) => Component<P, any>);

  export interface MutableRefObject<T> {
    current: T;
  }

  export interface RefObject<T> {
    readonly current: T | null;
  }

  export interface SyntheticEvent<T = HTMLElement, E = Event> {
    readonly nativeEvent: E;
    readonly currentTarget: T;
    readonly target: EventTarget;
    preventDefault(): void;
    stopPropagation(): void;
  }

  export interface FormEvent<T = HTMLElement> extends SyntheticEvent<T, Event> {}

  export interface ChangeEvent<T = HTMLElement> extends SyntheticEvent<T, Event> {
    readonly target: T;
  }

  export interface FocusEvent<T = HTMLElement> extends SyntheticEvent<T, globalThis.FocusEvent> {}

  export interface UIEvent<T = HTMLElement> extends SyntheticEvent<T, globalThis.UIEvent> {}

  export interface MouseEvent<T = HTMLElement> extends SyntheticEvent<T, globalThis.MouseEvent> {
    readonly clientX: number;
    readonly clientY: number;
    readonly shiftKey: boolean;
    readonly metaKey: boolean;
    readonly ctrlKey: boolean;
    readonly altKey: boolean;
  }

  export interface PointerEvent<T = HTMLElement> extends MouseEvent<T> {}

  export interface CompositionEvent<T = HTMLElement> extends SyntheticEvent<T, Event> {
    readonly data: string;
  }

  export interface KeyboardEvent<T = HTMLElement> extends SyntheticEvent<T, globalThis.KeyboardEvent> {
    readonly key: string;
    readonly shiftKey: boolean;
    readonly metaKey: boolean;
    readonly ctrlKey: boolean;
    readonly altKey: boolean;
  }

  export interface ClipboardEvent<T = HTMLElement> extends SyntheticEvent<T, Event> {
    readonly clipboardData: DataTransfer;
  }

  export interface HTMLProps<T = HTMLElement> {
    [key: string]: any;
    children?: ReactNode;
    ref?: RefObject<T> | MutableRefObject<T | null> | ((el: T | null) => void) | null;
    style?: CSSProperties | undefined;
    onClick?: ((ev: MouseEvent<T>) => void) | undefined;
    onMouseDown?: ((ev: MouseEvent<T>) => void) | undefined;
    onMouseEnter?: ((ev: MouseEvent<T>) => void) | undefined;
    onMouseLeave?: ((ev: MouseEvent<T>) => void) | undefined;
    onMouseUp?: ((ev: MouseEvent<T>) => void) | undefined;
    onPointerDown?: ((ev: PointerEvent<T>) => void) | undefined;
    onChange?: ((ev: ChangeEvent<T>) => void) | undefined;
    onInput?: ((ev: FormEvent<T>) => void) | undefined;
    onKeyDown?: ((ev: KeyboardEvent<T>) => void) | undefined;
    onKeyUp?: ((ev: KeyboardEvent<T>) => void) | undefined;
    onFocus?: ((ev: FocusEvent<T>) => void) | undefined;
    onBlur?: ((ev: FocusEvent<T>) => void) | undefined;
    onScroll?: ((ev: UIEvent<T>) => void) | undefined;
    onCopy?: ((ev: ClipboardEvent<T>) => void) | undefined;
    onCut?: ((ev: ClipboardEvent<T>) => void) | undefined;
    onPaste?: ((ev: ClipboardEvent<T>) => void) | undefined;
    onCompositionStart?: ((ev: CompositionEvent<T>) => void) | undefined;
    onCompositionUpdate?: ((ev: CompositionEvent<T>) => void) | undefined;
    onCompositionEnd?: ((ev: CompositionEvent<T>) => void) | undefined;
  }

  export function createContext<T>(defaultValue: T): {
    Provider: ComponentType<{ value: T; children?: ReactNode }>;
    Consumer: ComponentType<{ children: (value: T) => ReactNode }>;
  };
  export function useContext<T>(ctx: { Provider: unknown }): T;
  export function useRef<T>(initialValue: T): MutableRefObject<T>;
  export function useRef<T>(initialValue: T | null): RefObject<T>;
  export function useRef<T = undefined>(): MutableRefObject<T | undefined>;
  export function useState<T>(initial: T | (() => T)): [T, (next: T | ((prev: T) => T)) => void];
  export function useEffect(effect: () => void | (() => void), deps?: readonly unknown[]): void;
  export function useLayoutEffect(effect: () => void | (() => void), deps?: readonly unknown[]): void;
  export function useMemo<T>(factory: () => T, deps: readonly unknown[]): T;
  export function useCallback<T extends (...args: any[]) => any>(fn: T, deps: readonly unknown[]): T;
  export function useSyncExternalStore<T>(
    subscribe: (onStoreChange: () => void) => () => void,
    getSnapshot: () => T,
    getServerSnapshot?: () => T,
  ): T;
  export type IntrinsicAttributes = JSX.IntrinsicAttributes;
  export function memo<P extends object>(
    comp: (props: P & { children?: ReactNode }) => ReactNode,
  ): (props: P & JSX.IntrinsicAttributes & { children?: ReactNode }) => ReactNode;
  export class Component<P = object, S = object> {
    readonly props: Readonly<P> & { readonly children?: ReactNode };
    state: S;
    constructor(props: P);
    setState(partial: Partial<S>): void;
    render(): ReactNode;
  }
}

declare global {
  namespace JSX {
    type Element = { readonly __ravzJsx: true } | null;
    interface ElementClass {
      render(): unknown;
    }
    interface ElementAttributesProperty {
      props: {};
    }
    interface ElementChildrenAttribute {
      children: {};
    }
    interface IntrinsicAttributes {
      key?: string | number | null;
    }
    interface IntrinsicElements {
      div: import('react').HTMLProps<HTMLDivElement>;
      span: import('react').HTMLProps<HTMLSpanElement>;
      p: import('react').HTMLProps<HTMLParagraphElement>;
      h1: import('react').HTMLProps<HTMLHeadingElement>;
      a: import('react').HTMLProps<HTMLAnchorElement>;
      button: import('react').HTMLProps<HTMLButtonElement>;
      input: import('react').HTMLProps<HTMLInputElement>;
      select: import('react').HTMLProps<HTMLSelectElement>;
      option: import('react').HTMLProps<HTMLOptionElement>;
      blockquote: import('react').HTMLProps<HTMLQuoteElement>;
      figure: import('react').HTMLProps<HTMLElement>;
      figcaption: import('react').HTMLProps<HTMLElement>;
      img: import('react').HTMLProps<HTMLImageElement>;
      hr: import('react').HTMLProps<HTMLHRElement>;
      br: import('react').HTMLProps<HTMLBRElement>;
      code: import('react').HTMLProps<HTMLElement>;
      strong: import('react').HTMLProps<HTMLElement>;
      table: import('react').HTMLProps<HTMLTableElement>;
      tbody: import('react').HTMLProps<HTMLTableSectionElement>;
      tr: import('react').HTMLProps<HTMLTableRowElement>;
      td: import('react').HTMLProps<HTMLTableCellElement>;
      [elemName: string]: import('react').HTMLProps<HTMLElement>;
    }
  }
}

declare module 'react/jsx-runtime' {
  import type { HTMLProps, ReactNode } from 'react';
  export function jsx(type: unknown, props: Record<string, unknown>, key?: string | number): JSX.Element;
  export function jsxs(type: unknown, props: Record<string, unknown>, key?: string | number): JSX.Element;
  export function Fragment(props: { children?: ReactNode }): JSX.Element;
  export namespace JSX {
    export type Element = globalThis.JSX.Element;
    export interface ElementClass {
      render(): unknown;
    }
    export interface ElementAttributesProperty {
      props: {};
    }
    export interface ElementChildrenAttribute {
      children: {};
    }
    export interface IntrinsicAttributes {
      key?: string | number | null;
    }
    export interface IntrinsicElements {
      div: HTMLProps<HTMLDivElement>;
      span: HTMLProps<HTMLSpanElement>;
      p: HTMLProps<HTMLParagraphElement>;
      h1: HTMLProps<HTMLHeadingElement>;
      a: HTMLProps<HTMLAnchorElement>;
      button: HTMLProps<HTMLButtonElement>;
      input: HTMLProps<HTMLInputElement>;
      select: HTMLProps<HTMLSelectElement>;
      option: HTMLProps<HTMLOptionElement>;
      blockquote: HTMLProps<HTMLQuoteElement>;
      figure: HTMLProps<HTMLElement>;
      figcaption: HTMLProps<HTMLElement>;
      img: HTMLProps<HTMLImageElement>;
      hr: HTMLProps<HTMLHRElement>;
      br: HTMLProps<HTMLBRElement>;
      code: HTMLProps<HTMLElement>;
      strong: HTMLProps<HTMLElement>;
      table: HTMLProps<HTMLTableElement>;
      tbody: HTMLProps<HTMLTableSectionElement>;
      tr: HTMLProps<HTMLTableRowElement>;
      td: HTMLProps<HTMLTableCellElement>;
      [elemName: string]: HTMLProps<HTMLElement>;
    }
  }
}

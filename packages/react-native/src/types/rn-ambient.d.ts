declare module 'react' {
  export type ReactNode =
    | string
    | number
    | boolean
    | null
    | undefined
    | Iterable<ReactNode>
    | JSX.Element;

  export type ComponentType<P = object> =
    | ((props: P & { children?: ReactNode }) => ReactNode)
    | (new (props: P) => Component<P, any>);

  export interface MutableRefObject<T> {
    current: T;
  }

  export interface RefObject<T> {
    readonly current: T | null;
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
  export function useMemo<T>(factory: () => T, deps: readonly unknown[]): T;
  export function useCallback<T extends (...args: never[]) => unknown>(fn: T, deps: readonly unknown[]): T;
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
    interface IntrinsicElements { }
  }
}

declare module 'react/jsx-runtime' {
  import type { ReactNode } from 'react';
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
    export interface IntrinsicElements { }
  }
}

declare module 'react-native' {
  import type { ComponentType } from 'react';
  export type StyleProp<T> = T | readonly (T | false | null | undefined)[] | false | null | undefined;
  export type ViewStyle = Record<string, unknown>;
  export type TextStyle = Record<string, unknown>;
  export type AccessibilityRole =
    | 'none'
    | 'button'
    | 'link'
    | 'header'
    | 'image'
    | 'text'
    | 'checkbox'
    | 'summary';
  export interface AccessibilityState {
    disabled?: boolean;
    selected?: boolean;
    checked?: boolean | 'mixed';
    busy?: boolean;
    expanded?: boolean;
  }
  export const AccessibilityInfo: {
    announceForAccessibility(announcement: string): void;
  };
  export const NativeModules: Record<string, unknown>;
  export const Platform: {
    OS: 'ios' | 'android' | 'macos' | 'windows' | 'web';
    select<T>(specifics: Partial<Record<'ios' | 'android' | 'default', T>>): T;
  };
  export type AnyRnProps = Record<string, any>;
  export const View: ComponentType<AnyRnProps>;
  export const Text: ComponentType<AnyRnProps>;
  export const TextInput: ComponentType<AnyRnProps>;
  export const TouchableOpacity: ComponentType<AnyRnProps>;
  export const Pressable: ComponentType<AnyRnProps>;
  export const ScrollView: ComponentType<AnyRnProps>;
  export const FlatList: ComponentType<AnyRnProps>;
  export const Image: ComponentType<AnyRnProps>;
  export const KeyboardAvoidingView: ComponentType<AnyRnProps>;
  export const SafeAreaView: ComponentType<AnyRnProps>;
}

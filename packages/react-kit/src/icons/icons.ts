"use client";

/**
 * Icon Replacement Slot, `IconProvider`, `createIconSet`, and Safe Extension Icon Renderer
 * (`@ravz/react-kit`, §8.3, ADR-K03).
 */

import {
  createContext,
  createElement,
  useContext,
  useMemo,
  type ReactElement,
  type ReactNode,
} from 'react';
import {
  ICON_COMPONENTS,
  ICON_METADATA_BY_NAME,
  validateSafeIconPathData,
  type IconName,
  type RavzIconComponent,
  type RavzIconProps,
} from '@ravz/icons';

/** @public */
export type IconOverrideEntry =
  | RavzIconComponent
  | {
      readonly component: RavzIconComponent;
      readonly mirrorInRtl?: boolean | undefined;
    };

/** @public */
export type IconOverrides = Partial<Record<IconName, IconOverrideEntry>>;

/** @public */
export interface ResolvedIconEntry {
  readonly component: RavzIconComponent;
  readonly mirrorInRtl: boolean;
}

/** @public */
export type IconSetMap = Readonly<Record<IconName, ResolvedIconEntry>>;

function normalizeOverrideEntry(
  name: IconName,
  entry: unknown,
): ResolvedIconEntry | null {
  const defaultMeta = ICON_METADATA_BY_NAME[name];
  if (typeof entry === 'function') {
    return Object.freeze({
      component: entry as RavzIconComponent,
      mirrorInRtl: defaultMeta.mirrorInRtl,
    });
  }
  if (
    typeof entry === 'object' &&
    entry !== null &&
    'component' in entry &&
    typeof (entry as { component: unknown }).component === 'function'
  ) {
    const obj = entry as { component: RavzIconComponent; mirrorInRtl?: boolean };
    return Object.freeze({
      component: obj.component,
      mirrorInRtl: obj.mirrorInRtl ?? defaultMeta.mirrorInRtl,
    });
  }
  return null;
}

const DEFAULT_ICON_SET: IconSetMap = Object.freeze(
  (Object.keys(ICON_COMPONENTS) as IconName[]).reduce((acc, name) => {
    acc[name] = Object.freeze({
      component: ICON_COMPONENTS[name],
      mirrorInRtl: ICON_METADATA_BY_NAME[name].mirrorInRtl,
    });
    return acc;
  }, {} as Record<IconName, ResolvedIconEntry>),
);

/**
 * Builds a complete, validated `IconSetMap` from partial or full icon overrides (`§8.3`).
 * Invalid overrides fall back to the built-in icon with a development warning and never throw.
 * @public
 */
export function createIconSet(overrides?: IconOverrides | undefined): IconSetMap {
  if (!overrides) return DEFAULT_ICON_SET;
  const merged: Record<IconName, ResolvedIconEntry> = { ...DEFAULT_ICON_SET };
  for (const [rawName, rawEntry] of Object.entries(overrides)) {
    if (!(rawName in ICON_COMPONENTS)) {
      if (typeof console !== 'undefined') {
        console.warn(`[ravz/icons] Unknown icon override '${rawName}' ignored.`);
      }
      continue;
    }
    const name = rawName as IconName;
    if (rawEntry === undefined) continue;
    const normalized = normalizeOverrideEntry(name, rawEntry);
    if (!normalized) {
      if (typeof console !== 'undefined') {
        console.warn(`[ravz/icons] Invalid icon override for '${name}'; falling back to built-in icon.`);
      }
      continue;
    }
    merged[name] = normalized;
  }
  return Object.freeze(merged);
}

const IconSetContext = createContext<IconSetMap>(DEFAULT_ICON_SET);

/** @public */
export function useIconSet(): IconSetMap {
  return useContext(IconSetContext);
}

/** @public */
export interface IconProviderProps {
  readonly icons?: IconOverrides | undefined;
  readonly children?: ReactNode | undefined;
}

/** @public */
export function IconProvider(props: IconProviderProps): ReactElement {
  const parent = useContext(IconSetContext);
  const value = useMemo<IconSetMap>(() => {
    if (!props.icons) return parent;
    const baseOverrides: Record<string, IconOverrideEntry> = {};
    for (const [k, v] of Object.entries(parent)) {
      baseOverrides[k] = v;
    }
    return createIconSet({ ...(baseOverrides as IconOverrides), ...props.icons });
  }, [parent, props.icons]);
  return createElement(IconSetContext.Provider, { value }, props.children);
}
IconProvider.displayName = 'IconProvider';

/** @public */
export interface KitIconProps extends RavzIconProps {
  readonly name: IconName;
}

/**
 * Renders an icon from the enclosing `IconProvider` (or built-in Lucide set), honoring `mirrorInRtl` (`§8.3`).
 * @public
 */
export function KitIcon(props: KitIconProps): ReactElement {
  const { name, mirrorInRtl, ...rest } = props;
  const set = useIconSet();
  const entry = set[name] ?? DEFAULT_ICON_SET.warning;
  const effectiveMirror = mirrorInRtl ?? entry.mirrorInRtl;
  return createElement(entry.component, {
    ...rest,
    mirrorInRtl: effectiveMirror,
    'data-ravz-mirror-rtl': effectiveMirror ? 'true' : undefined,
  });
}
KitIcon.displayName = 'KitIcon';

/**
 * Safely renders an extension-contributed icon (`§8.3`, `§16.4`).
 * Accepts either a known built-in `IconName` or a JSON-encoded `SafeIconPathSpec`;
 * rejects arbitrary markup and falls back to the generic `plus` icon.
 * @public
 */
export function ExtensionIcon(props: {
  readonly iconData: string | null | undefined;
  readonly size?: number | undefined;
}): ReactElement {
  const { iconData, size = 16 } = props;
  if (iconData && iconData in ICON_COMPONENTS) {
    return createElement(KitIcon, { name: iconData as IconName, size });
  }
  if (iconData && iconData.trim().startsWith('{')) {
    try {
      const parsed = validateSafeIconPathData(JSON.parse(iconData));
      if (parsed) {
        return createElement(
          'svg',
          {
            xmlns: 'http://www.w3.org/2000/svg',
            width: size,
            height: size,
            viewBox: parsed.viewBox,
            fill: 'none',
            stroke: 'currentColor',
            strokeWidth: 2,
            strokeLinecap: 'round',
            strokeLinejoin: 'round',
            'aria-hidden': true,
            'data-ravz-mirror-rtl': parsed.mirrorInRtl ? 'true' : undefined,
          },
          ...parsed.paths.map((d, idx) => createElement('path', { key: idx, d })),
        );
      }
    } catch {
      // Fall through to generic icon
    }
  }
  return createElement(KitIcon, { name: 'plus', size });
}
ExtensionIcon.displayName = 'ExtensionIcon';

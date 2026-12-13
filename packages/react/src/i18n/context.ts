"use client";

/**
 * React Internationalization Message Catalog Context (`@ravz/react/src/i18n/context.ts`, §11.5).
 */

import { createContext, createElement, useContext, useMemo, type ReactElement, type ReactNode } from 'react';
import { DEFAULT_ENGLISH_MESSAGES, type MessageCatalog } from '@ravz/web';

const MessagesContext = createContext<MessageCatalog>(DEFAULT_ENGLISH_MESSAGES);

/** @public */
export interface RavzMessagesProviderProps {
  readonly messages?: Partial<MessageCatalog> | undefined;
  readonly children?: ReactNode | undefined;
}

/** @public */
export function RavzMessagesProvider(props: RavzMessagesProviderProps): ReactElement {
  const merged = useMemo<MessageCatalog>(() => {
    const ov = props.messages;
    if (!ov) return DEFAULT_ENGLISH_MESSAGES;
    return Object.freeze({
      commandApplied: ov.commandApplied ?? DEFAULT_ENGLISH_MESSAGES.commandApplied,
      undoApplied: ov.undoApplied ?? DEFAULT_ENGLISH_MESSAGES.undoApplied,
      redoApplied: ov.redoApplied ?? DEFAULT_ENGLISH_MESSAGES.redoApplied,
      modeChanged: ov.modeChanged ?? DEFAULT_ENGLISH_MESSAGES.modeChanged,
      unsupportedBlockLabel: ov.unsupportedBlockLabel ?? DEFAULT_ENGLISH_MESSAGES.unsupportedBlockLabel,
      islandDefaultLabel: ov.islandDefaultLabel ?? DEFAULT_ENGLISH_MESSAGES.islandDefaultLabel,
      imageMissingAltLabel: ov.imageMissingAltLabel ?? DEFAULT_ENGLISH_MESSAGES.imageMissingAltLabel,
      moreActionsLabel: ov.moreActionsLabel ?? DEFAULT_ENGLISH_MESSAGES.moreActionsLabel,
      closeDialogLabel: ov.closeDialogLabel ?? DEFAULT_ENGLISH_MESSAGES.closeDialogLabel,
      diagnosticWarning: ov.diagnosticWarning ?? DEFAULT_ENGLISH_MESSAGES.diagnosticWarning,
    });
  }, [props.messages]);

  return createElement(MessagesContext.Provider, { value: merged }, props.children);
}

/** @public */
export function useRavzMessages(): MessageCatalog {
  return useContext(MessagesContext);
}

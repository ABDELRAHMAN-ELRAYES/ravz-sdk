"use client";

/**
 * Editable Non-Block Page Title (`@ravz/react-kit/src/surfaces/page-title.ts`).
 *
 * Stored in `DocumentMetadata.title` via `UpdateDocumentMetadata` (not a document block:
 * cannot be deleted with Backspace, cannot be dragged, and has no block handle).
 * Pressing `Enter` or `ArrowDown` moves focus smoothly into the first block of the document.
 */

import {
  createElement,
  useEffect,
  useRef,
  useState,
  type ChangeEvent,
  type KeyboardEvent,
  type ReactElement,
} from 'react';
import { useCommands, useDocumentTitle } from '@ravz/react';

/** @public */
export interface PageTitleOptions {
  readonly placeholder?: string | undefined;
  readonly defaultTitle?: string | undefined;
}

/** @public */
export interface PageTitleProps {
  readonly placeholder?: string | undefined;
  readonly defaultTitle?: string | undefined;
  readonly readOnly?: boolean | undefined;
  readonly className?: string | undefined;
  readonly onTitleChange?: ((title: string) => void) | undefined;
  readonly onFocusFirstBlock?: (() => void) | undefined;
}

/**
 * Editable Page Title rendered above the document blocks.
 * @public
 */
export function PageTitle(props: PageTitleProps): ReactElement {
  const {
    placeholder = 'Untitled',
    defaultTitle,
    readOnly = false,
    className,
    onTitleChange,
    onFocusFirstBlock,
  } = props;

  const engineTitle = useDocumentTitle();
  const { dispatch } = useCommands();
  const [localValue, setLocalValue] = useState<string>(defaultTitle ?? engineTitle);
  const seededRef = useRef(false);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);

  useEffect(() => {
    if (engineTitle && engineTitle !== localValue) {
      setLocalValue(engineTitle);
    }
  }, [engineTitle]);

  useEffect(() => {
    if (!seededRef.current && defaultTitle && !engineTitle && !readOnly) {
      seededRef.current = true;
      dispatch({ name: 'UpdateDocumentMetadata', patch: { title: defaultTitle } });
    }
  }, [defaultTitle, dispatch, engineTitle, readOnly]);

  // Auto-fit textarea height cleanly to wrapped title lines
  useEffect(() => {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${el.scrollHeight}px`;
  }, [localValue]);

  const handleChange = (ev: ChangeEvent<HTMLTextAreaElement>): void => {
    const next = ev.target.value.replace(/[\r\n]+/g, ' ');
    setLocalValue(next);
    if (!readOnly) {
      dispatch({ name: 'UpdateDocumentMetadata', patch: { title: next } });
      onTitleChange?.(next);
    }
  };

  const handleKeyDown = (ev: KeyboardEvent<HTMLTextAreaElement>): void => {
    if (ev.key === 'Enter' || ev.key === 'ArrowDown') {
      ev.preventDefault();
      onFocusFirstBlock?.();
    }
  };

  return createElement(
    'div',
    { 'data-ravz-part': 'page-title', className },
    createElement('textarea', {
      ref: textareaRef,
      rows: 1,
      value: localValue,
      readOnly,
      placeholder,
      'aria-label': 'Page title',
      spellCheck: true,
      onChange: handleChange,
      onKeyDown: handleKeyDown,
    }),
  );
}

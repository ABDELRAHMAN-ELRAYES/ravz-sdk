"use client";

import { createElement, type ReactElement } from 'react';
import { RavzEditor } from '@ravz/react-kit';

export function NextEditorClient(): ReactElement {
  return createElement(RavzEditor, {
    theme: 'system',
    toolbar: 'default',
    layout: { minHeight: 360, scrollMode: 'host', contentWidth: 'readable', portal: 'root' },
  });
}

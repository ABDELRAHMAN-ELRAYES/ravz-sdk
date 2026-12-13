/**
 * Next.js App Router Server Component rendering the `"use client"` `<NextEditorClient />` boundary.
 */

import { createElement, type ReactElement } from 'react';
import { NextEditorClient } from './editor-client';

export default function HomePage(): ReactElement {
  return createElement(
    'main',
    null,
    createElement('h1', null, 'Ravz Editor — Next.js App Router SSR Sample'),
    createElement(NextEditorClient, null),
  );
}

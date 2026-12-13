/**
 * Entrypoint for the Ravz SDK Interactive React Web App (`apps/example-react-complete`).
 */

import '@ravz/react-kit/styles.css';
import './app.css';

import { createElement, StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { CompleteEditorDemo } from './App';

export { CompleteEditorDemo };

if (typeof document !== 'undefined') {
  const rootEl = document.getElementById('root');
  if (rootEl) {
    createRoot(rootEl).render(createElement(StrictMode, null, createElement(CompleteEditorDemo)));
  }
}

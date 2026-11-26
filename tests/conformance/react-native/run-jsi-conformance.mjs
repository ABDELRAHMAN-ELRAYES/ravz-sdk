import assert from 'node:assert/strict';

import { nativeHost } from './jsi-suites/helpers.mjs';
import { runEditorTransactionsViaFfi } from './jsi-suites/editor-tx.mjs';
import { runExtensionsViaFfi } from './jsi-suites/extensions.mjs';
import { runImeCompositionViaFfi } from './jsi-suites/ime.mjs';
import { runRichTextUnicodeViaFfi } from './jsi-suites/rich-text.mjs';
import {
  runMultilingualFixtureRoundtrip,
  runSerializationViaFfi,
} from './jsi-suites/serialization.mjs';

assert.equal(nativeHost.abiVersion(), 1);
assert.equal(nativeHost.extensionAbiVersion(), 1);
const rtCount = runRichTextUnicodeViaFfi();
const serCount = runSerializationViaFfi();
const txCount = runEditorTransactionsViaFfi();
const imeCount = runImeCompositionViaFfi();
const extCount = runExtensionsViaFfi();
const fixCount = runMultilingualFixtureRoundtrip();

console.log(
  `[run-jsi-conformance] OK — rich-text(${rtCount}) + serialization(${serCount}) + editor-tx(${txCount}) + ime(${imeCount}) + extensions(${extCount}) + multilingual-fixture(${fixCount}) passed through real libravz_ffi.`,
);

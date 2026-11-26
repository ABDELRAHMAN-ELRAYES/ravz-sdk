/**
 * Computes a minimal UTF-16 code-unit diff without splitting surrogate pairs (`[\uD800-\uDBFF][\uDC00-\uDFFF]`).
 */
export function computeMinimalUtf16Diff(
  prevText: string,
  nextText: string,
): { startUtf16: number; endUtf16: number; insertText: string } {
  const minLen = Math.min(prevText.length, nextText.length);
  let prefix = 0;
  while (prefix < minLen && prevText.charCodeAt(prefix) === nextText.charCodeAt(prefix)) {
    prefix += 1;
  }
  // Never leave `prefix` between a high and low UTF-16 surrogate pair
  if (prefix > 0) {
    const prevCh = prevText.charCodeAt(prefix - 1);
    if (prevCh >= 0xd800 && prevCh <= 0xdbff) {
      prefix -= 1;
    }
  }

  let prevEnd = prevText.length;
  let nextEnd = nextText.length;
  while (
    prevEnd > prefix &&
    nextEnd > prefix &&
    prevText.charCodeAt(prevEnd - 1) === nextText.charCodeAt(nextEnd - 1)
  ) {
    prevEnd -= 1;
    nextEnd -= 1;
  }
  // Never split a surrogate pair on the trailing boundary
  if (prevEnd < prevText.length) {
    const ch = prevText.charCodeAt(prevEnd);
    if (ch >= 0xdc00 && ch <= 0xdfff && prevEnd > prefix && nextEnd > prefix) {
      prevEnd += 1;
      nextEnd += 1;
    }
  }

  return {
    startUtf16: prefix,
    endUtf16: prevEnd,
    insertText: nextText.slice(prefix, nextEnd),
  };
}

/** Checks whether a URL uses an allowlisted safe hyperlink scheme (`https`, `http`, `mailto`, `tel`). */
export function isSafeHref(raw: string): boolean {
  const trimmed = raw.trim().toLowerCase();
  return (
    trimmed.startsWith('https://') ||
    trimmed.startsWith('http://') ||
    trimmed.startsWith('mailto:') ||
    trimmed.startsWith('tel:')
  );
}

/** Checks whether a media/bookmark URL uses `https://` or `http://`. */
export function isSafeHttpUrl(url: string | undefined): url is string {
  if (!url) return false;
  const lower = url.trim().toLowerCase();
  return lower.startsWith('https://') || lower.startsWith('http://');
}

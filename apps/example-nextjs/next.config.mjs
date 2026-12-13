/**
 * Next.js strict-CSP configuration for Ravz SDK (`Phase 7 §16.2`, `§17.3`).
 * Allows prebuilt `@ravz/react-kit/styles.css` (`style-src 'self'`) and WASM compilation (`'wasm-unsafe-eval'`).
 */
const cspHeader = [
  "default-src 'self'",
  "script-src 'self' 'wasm-unsafe-eval'",
  "style-src 'self'",
  "img-src 'self' data: blob:",
  "object-src 'none'",
  "base-uri 'self'",
  "require-trusted-types-for 'script'",
].join('; ');

export default {
  async headers() {
    return [
      {
        source: '/(.*)',
        headers: [{ key: 'Content-Security-Policy', value: cspHeader }],
      },
    ];
  },
};

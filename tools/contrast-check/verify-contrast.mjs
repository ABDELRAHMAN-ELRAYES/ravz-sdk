import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { resolveTokens } from '../tokens-gen/generate.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');
const DEFAULT_TOKENS_PATH = path.join(ROOT, 'contracts/tokens/tokens.json');

export function parseRgbaColor(raw) {
  if (typeof raw !== 'string') {
    throw new Error(`Expected string color, got ${typeof raw}`);
  }
  const s = raw.trim();
  const hexMatch = /^#([0-9A-Fa-f]{6})$/.exec(s);
  if (hexMatch) {
    const hex = hexMatch[1];
    return {
      r: parseInt(hex.slice(0, 2), 16),
      g: parseInt(hex.slice(2, 4), 16),
      b: parseInt(hex.slice(4, 6), 16),
      a: 1,
    };
  }
  const rgbMatch = /^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*(?:,\s*([0-9.]+)\s*)?\)$/.exec(s);
  if (rgbMatch) {
    const r = Number(rgbMatch[1]);
    const g = Number(rgbMatch[2]);
    const b = Number(rgbMatch[3]);
    const a = rgbMatch[4] !== undefined ? Number(rgbMatch[4]) : 1;
    if (r <= 255 && g <= 255 && b <= 255 && a >= 0 && a <= 1) {
      return { r, g, b, a };
    }
  }
  throw new Error(`Unsupported color syntax for contrast calculation: '${raw}'`);
}

export function compositeOverOpaque(fg, bg) {
  const alpha = fg.a + bg.a * (1 - fg.a);
  if (alpha === 0) return { r: 0, g: 0, b: 0, a: 0 };
  return {
    r: (fg.r * fg.a + bg.r * bg.a * (1 - fg.a)) / alpha,
    g: (fg.g * fg.a + bg.g * bg.a * (1 - fg.a)) / alpha,
    b: (fg.b * fg.a + bg.b * bg.a * (1 - fg.a)) / alpha,
    a: alpha,
  };
}

export function relativeLuminance(rgb) {
  const chan = (c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * chan(rgb.r) + 0.7152 * chan(rgb.g) + 0.0722 * chan(rgb.b);
}

export function contrastRatioFromRgb(fg, bg) {
  const l1 = relativeLuminance(fg);
  const l2 = relativeLuminance(bg);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

export function auditTokenContrast(rawSource) {
  const { modes, resolvedByMode, pairings } = resolveTokens(rawSource);
  const rows = [];
  const failures = [];

  for (const pairing of pairings) {
    for (const mode of modes) {
      const modeMap = resolvedByMode[mode];
      const baseSurface = pairing.compositeOver
        ? parseRgbaColor(modeMap[pairing.compositeOver].value)
        : { r: 255, g: 255, b: 255, a: 1 };

      let bg = parseRgbaColor(modeMap[pairing.background].value);
      if (bg.a < 1) {
        bg = compositeOverOpaque(bg, baseSurface);
      }

      let fg = parseRgbaColor(modeMap[pairing.foreground].value);
      if (fg.a < 1) {
        fg = compositeOverOpaque(fg, bg);
      }

      const ratio = Number(contrastRatioFromRgb(fg, bg).toFixed(2));
      const isHighContrast = mode.startsWith('high-contrast');
      const required = isHighContrast ? pairing.highContrastMinRatio : pairing.minRatio;

      let passed = true;
      let note = '';
      if (pairing.exempt) {
        // Disabled controls are exempt from WCAG AA ratio, but MUST remain visually distinct from enabled textPrimary (§6.5)
        const enabledFg = parseRgbaColor(modeMap.textPrimary.value);
        const diffFromEnabled = contrastRatioFromRgb(fg, enabledFg);
        passed = diffFromEnabled >= 1.25;
        note = passed
          ? `exempt (distinct from textPrimary: ${diffFromEnabled.toFixed(2)}:1)`
          : `exempt control indistinguishable from textPrimary (${diffFromEnabled.toFixed(2)}:1 < 1.25:1)`;
      } else {
        passed = ratio >= required;
        if (!passed) {
          note = `ratio ${ratio}:1 < required ${required}:1`;
        }
      }

      const record = {
        id: pairing.id,
        mode,
        role: pairing.role,
        foreground: modeMap[pairing.foreground].value,
        background: modeMap[pairing.background].value,
        ratio,
        required,
        exempt: Boolean(pairing.exempt),
        passed,
        note,
      };
      rows.push(record);
      if (!passed) {
        failures.push(record);
      }
    }
  }

  return { rows, failures };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const raw = fs.readFileSync(DEFAULT_TOKENS_PATH, 'utf8');
  const { rows, failures } = auditTokenContrast(raw);

  if (process.argv.includes('--json')) {
    console.log(JSON.stringify({ totalChecks: rows.length, failures: failures.length, rows }, null, 2));
  }

  if (failures.length > 0) {
    console.error(`[contrast-check] FAILED (${failures.length} contrast violations):`);
    for (const f of failures) {
      console.error(`  - [${f.mode}] ${f.id} (${f.role}): ${f.ratio}:1 (required >= ${f.required}:1) ${f.note}`);
    }
    process.exit(1);
  }

  const minText = Math.min(
    ...rows.filter((r) => !r.exempt && r.role === 'normal-text' && !r.mode.startsWith('high-contrast')).map((r) => r.ratio),
  );
  const minHcText = Math.min(
    ...rows.filter((r) => !r.exempt && r.role === 'normal-text' && r.mode.startsWith('high-contrast')).map((r) => r.ratio),
  );
  const minUi = Math.min(
    ...rows.filter((r) => !r.exempt && (r.role === 'ui-boundary' || r.role === 'focus-indicator')).map((r) => r.ratio),
  );

  console.log(
    `[contrast-check] OK — ${rows.length} pairing×mode checks passed (min normal-text=${minText}:1 >= 4.5:1, min high-contrast-text=${minHcText}:1 >= 7.0:1, min UI/focus=${minUi}:1 >= 3.0:1).`,
  );
}

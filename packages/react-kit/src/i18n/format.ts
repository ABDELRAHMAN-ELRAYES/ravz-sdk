import { DEFAULT_KIT_MESSAGES } from './en';
import type { KitMessages, MessageKey, MessageRef, PartialKitMessages } from './messages';

/**
 * Merges partial message overrides onto the official English dictionary (`§14.1`).
 * @public
 */
export function resolveMessages(overrides?: PartialKitMessages | undefined): KitMessages {
  if (!overrides) return DEFAULT_KIT_MESSAGES;
  return Object.freeze({ ...DEFAULT_KIT_MESSAGES, ...overrides });
}

/**
 * Formats a message key or literal `{ text }` reference with simple `{param}` interpolation.
 * Always produces plain text, never HTML markup (`§14.1`, `§16.5`).
 * @public
 */
export function formatMessage(
  messages: KitMessages,
  ref: MessageRef,
  params?: Readonly<Record<string, string | number>> | undefined,
): string {
  const template = typeof ref === 'string' ? messages[ref] : ref.text;
  if (!params) return template;
  return template.replace(/\{([a-zA-Z0-9_]+)\}/g, (_match, key: string) => {
    const val = params[key];
    return val !== undefined ? String(val) : '';
  });
}

/**
 * Maps an engine refusal error code (for example `CMD-READ-ONLY`, `TXT-UNSAFE-URL`)
 * to its localized explanatory string with a generic fallback (`§14.1`).
 * @public
 */
export function formatRefusalReason(messages: KitMessages, code: string | null | undefined): string {
  if (!code) return messages['refusal.default'];
  const key = `refusal.${code}` as MessageKey;
  return key in messages ? messages[key] : messages['refusal.default'];
}

/**
 * Formats slash-menu result counts using the platform's `Intl.PluralRules` (`§14.1`).
 * @public
 */
export function formatSlashResultCount(
  messages: KitMessages,
  count: number,
  locale = 'en',
): string {
  if (count === 0) return messages['slash.empty'];
  let category: Intl.LDMLPluralRule = count === 1 ? 'one' : 'other';
  try {
    category = new Intl.PluralRules(locale).select(count);
  } catch {
    category = count === 1 ? 'one' : 'other';
  }
  const key: MessageKey = category === 'one' ? 'slash.resultsOne' : 'slash.resultsOther';
  return formatMessage(messages, key, { count });
}

const PSEUDO_MAP: Readonly<Record<string, string>> = {
  a: 'á',
  e: 'é',
  i: 'í',
  o: 'ó',
  u: 'ú',
  A: 'Á',
  E: 'É',
  I: 'Í',
  O: 'Ó',
  U: 'Ú',
  c: 'ç',
  n: 'ñ',
};

/**
 * Generates an accented, bracketed, ~40% expanded pseudo-locale dictionary (`en-XA`)
 * to catch hardcoded strings, truncation, and toolbar overflow in automated suites (`§14.3`).
 * @public
 */
export function createPseudoLocaleMessages(base: KitMessages = DEFAULT_KIT_MESSAGES): KitMessages {
  const out: Record<string, string> = {};
  for (const [k, raw] of Object.entries(base)) {
    // Preserve `{param}` placeholders intact while accenting surrounding text
    const accented = raw.replace(/\{[^}]+\}|[a-zA-Z]/g, (token) => {
      if (token.startsWith('{')) return token;
      return PSEUDO_MAP[token] ?? token;
    });
    const padLen = Math.max(2, Math.ceil(raw.length * 0.4));
    const pad = '·'.repeat(Math.min(padLen, 12));
    out[k] = `[${accented} ${pad}]`;
  }
  return Object.freeze(out as KitMessages);
}

/**
 * Arabic (`ar`) RTL sample translation fixture used for automated RTL layout, mirroring,
 * and direction testing (`§14.3`). Not an official shipped locale in v1.
 * @public
 */
export const ARABIC_TEST_MESSAGES: PartialKitMessages = Object.freeze({
  'editor.accessibleName': 'محرر المستندات',
  'editor.placeholder': 'اكتب / لعرض الأوامر…',
  'editor.loading': 'جاري تحميل المحرر…',
  'toolbar.label': 'شريط التنسيق',
  'toolbar.selectionLabel': 'شريط تنسيق التحديد',
  'toolbar.more': 'المزيد من الخيارات',
  'toolbar.bold': 'غامق',
  'toolbar.italic': 'مائل',
  'toolbar.underline': 'تسطير',
  'toolbar.strikethrough': 'يتوسطه خط',
  'toolbar.code': 'كود مضمن',
  'toolbar.link': 'رابط',
  'toolbar.blockType': 'نوع الكتلة',
  'toolbar.bulletedList': 'قائمة نقطية',
  'toolbar.numberedList': 'قائمة مرقمة',
  'toolbar.todoList': 'قائمة مهام',
  'toolbar.quote': 'اقتباس',
  'toolbar.callout': 'تنبيه',
  'toolbar.codeBlock': 'كتلة كود',
  'toolbar.divider': 'فاصل',
  'toolbar.image': 'صورة',
  'toolbar.table': 'جدول',
  'toolbar.indent': 'زيادة المسافة البادئة',
  'toolbar.outdent': 'تقليل المسافة البادئة',
  'toolbar.undo': 'تراجع',
  'toolbar.redo': 'إعادة',
  'block.paragraph': 'فقرة',
  'block.heading1': 'عنوان 1',
  'block.heading2': 'عنوان 2',
  'block.heading3': 'عنوان 3',
  'slash.label': 'أوامر إدراج الكتل',
  'slash.empty': 'لا توجد أوامر مطابقة',
  'blockHandle.insertBelow': 'إدراج كتلة أسفل',
  'blockHandle.actions': 'إجراءات الكتلة',
  'refusal.CMD-READ-ONLY': 'غير متاح في وضع القراءة فقط',
});

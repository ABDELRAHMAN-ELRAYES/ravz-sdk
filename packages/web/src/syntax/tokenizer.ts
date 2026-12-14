/**
 * Zero-Dependency Linear-Time Multi-Language Syntax Tokenizer
 * (`@ravz/web/src/syntax/tokenizer.ts`).
 *
 * Supports all 20 built-in code block languages (`typescript`, `javascript`, `rust`, `python`,
 * `go`, `c`, `cpp`, `csharp`, `java`, `kotlin`, `swift`, `dart`, `html`, `css`, `json`,
 * `yaml`, `sql`, `bash`, `markdown`, `plain`) in O(n) single-pass UTF-16 offset tokenization
 * without backtracking regexes or external dependencies.
 */

export type SyntaxTokenKind =
  | 'keyword'
  | 'type'
  | 'string'
  | 'number'
  | 'comment'
  | 'function'
  | 'operator'
  | 'macro'
  | 'tag'
  | 'attr'
  | 'property'
  | 'punctuation';

export interface SyntaxTokenSpan {
  readonly start: number;
  readonly end: number;
  readonly kind: SyntaxTokenKind;
}

const MAX_HIGHLIGHT_CHARS = 65536;

interface LangGrammar {
  readonly keywords: ReadonlySet<string>;
  readonly types: ReadonlySet<string>;
  readonly lineComment?: string;
  readonly hashComment?: boolean;
  readonly blockComment?: boolean;
  readonly backtickString?: boolean;
  readonly singleQuoteString?: boolean;
  readonly rustMacros?: boolean;
  readonly sqlMode?: boolean;
}

function wordSet(list: string): ReadonlySet<string> {
  return new Set(list.split(' ').filter(Boolean));
}

const C_LIKE_TYPES = wordSet(
  'void bool char short int long float double size_t usize isize i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 str String Vec Option Result Box Arc Rc Map Set Array Promise Record Partial Readonly Number Boolean Object Symbol BigInt Date Error RegExp Uint8Array Int32Array HTMLElement Document Window Node',
);

const GRAMMARS: Record<string, LangGrammar> = {
  typescript: {
    keywords: wordSet(
      'async await break case catch class const continue debugger default delete do else enum export extends false finally for from function get if implements import in instanceof interface keyof let module namespace new null of package private protected public readonly return set static super switch this throw true try type typeof undefined var void while with yield as satisfies infer is',
    ),
    types: wordSet('string number boolean any unknown never void object symbol bigint Array Promise Record Map Set Partial Required Readonly Pick Omit Exclude Extract HTMLElement Element Node'),
    lineComment: '//',
    blockComment: true,
    backtickString: true,
    singleQuoteString: true,
  },
  javascript: {
    keywords: wordSet(
      'async await break case catch class const continue debugger default delete do else export extends false finally for from function get if import in instanceof let new null of return set static super switch this throw true try typeof undefined var void while with yield',
    ),
    types: wordSet('Array Object String Number Boolean Map Set Promise Date RegExp Error Symbol BigInt JSON Math console window document'),
    lineComment: '//',
    blockComment: true,
    backtickString: true,
    singleQuoteString: true,
  },
  rust: {
    keywords: wordSet(
      'as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while',
    ),
    types: wordSet('bool char str i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64 String Vec Option Result Some None Ok Err Box Arc Rc HashMap BTreeMap HashSet BTreeSet Pin Future'),
    lineComment: '//',
    blockComment: true,
    singleQuoteString: false,
    rustMacros: true,
  },
  python: {
    keywords: wordSet(
      'False None True and as assert async await break class continue def del elif else except finally for from global if import in is lambda nonlocal not or pass raise return try while with yield match case',
    ),
    types: wordSet('int float str bool list dict tuple set frozenset bytes bytearray object type Exception ValueError TypeError KeyError range len print self cls'),
    hashComment: true,
    singleQuoteString: true,
  },
  go: {
    keywords: wordSet(
      'break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var true false nil iota',
    ),
    types: wordSet('bool byte complex64 complex128 error float32 float64 int int8 int16 int32 int64 rune string uint uint8 uint16 uint32 uint64 uintptr any comparable'),
    lineComment: '//',
    blockComment: true,
    backtickString: true,
    singleQuoteString: true,
  },
  c: {
    keywords: wordSet(
      'auto break case char const continue default do double else enum extern float for goto if inline int long register restrict return short signed sizeof static struct switch typedef union unsigned void volatile while NULL true false',
    ),
    types: C_LIKE_TYPES,
    lineComment: '//',
    blockComment: true,
    singleQuoteString: true,
  },
  cpp: {
    keywords: wordSet(
      'alignas alignof and asm auto bool break case catch char class concept const consteval constexpr constinit continue co_await co_return co_yield decltype default delete do double dynamic_cast else enum explicit export extern false float for friend goto if inline int long mutable namespace new noexcept nullptr operator private protected public register reinterpret_cast requires return short signed sizeof static static_assert static_cast struct switch template this throw true try typedef typeid typename union unsigned using virtual void volatile while',
    ),
    types: wordSet('std string vector map unordered_map set optional variant unique_ptr shared_ptr size_t int32_t int64_t uint32_t uint64_t'),
    lineComment: '//',
    blockComment: true,
    singleQuoteString: true,
  },
  csharp: {
    keywords: wordSet(
      'abstract as async await base bool break byte case catch char checked class const continue decimal default delegate do double else enum event explicit extern false finally fixed float for foreach goto if implicit in int interface internal is lock long namespace new null object operator out override params private protected public readonly record ref return sbyte sealed short sizeof stackalloc static string struct switch this throw true try typeof uint ulong unchecked unsafe ushort using var virtual void volatile while yield',
    ),
    types: wordSet('Task List Dictionary HashSet IEnumerable Action Func Console String Int32 Boolean Guid DateTime'),
    lineComment: '//',
    blockComment: true,
    singleQuoteString: true,
  },
  java: {
    keywords: wordSet(
      'abstract assert boolean break byte case catch char class const continue default do double else enum extends false final finally float for goto if implements import instanceof int interface long native new null package private protected public record return short static strictfp super switch synchronized this throw throws transient true try var void volatile while yield',
    ),
    types: wordSet('String Integer Long Double Boolean Object List Map Set ArrayList HashMap Optional Stream System Exception'),
    lineComment: '//',
    blockComment: true,
    singleQuoteString: true,
  },
  kotlin: {
    keywords: wordSet(
      'as break class continue do else false for fun if in interface is null object package return super this throw true try typealias typeof val var when while by catch constructor delegate dynamic field file finally get import init param property receiver set setparam value where actual abstract annotation companion const crossinline data enum expect external final infix inline inner internal lateinit noinline open operator out override private protected public reified sealed suspend tailrec vararg',
    ),
    types: wordSet('Int Long Double Float Boolean String Char Unit Any Nothing List MutableList Map MutableMap Set Pair Triple'),
    lineComment: '//',
    blockComment: true,
    singleQuoteString: true,
  },
  swift: {
    keywords: wordSet(
      'associatedtype class deinit enum extension fileprivate func import init inout internal let open operator private precedencegroup protocol public rethrows static struct subscript typealias var break case catch continue default defer do else fallthrough for guard if in repeat return throw switch where while as Any false is nil self Self super true try async await actor',
    ),
    types: wordSet('Int Double Float Bool String Character Array Dictionary Set Optional Result Error Void'),
    lineComment: '//',
    blockComment: true,
  },
  dart: {
    keywords: wordSet(
      'abstract as assert async await base break case catch class const continue covariant default deferred do dynamic else enum export extends extension external factory false final finally for Function get hide if implements import in interface is late library mixin new null of on operator part required rethrow return sealed set show static super switch sync this throw true try typedef var void when while with yield',
    ),
    types: wordSet('int double num bool String List Map Set Future Stream Iterable Widget BuildContext State'),
    lineComment: '//',
    blockComment: true,
    singleQuoteString: true,
  },
  sql: {
    keywords: wordSet(
      'SELECT FROM WHERE INSERT INTO VALUES UPDATE SET DELETE CREATE TABLE DROP ALTER INDEX VIEW JOIN INNER LEFT RIGHT FULL OUTER ON AS AND OR NOT IN IS NULL TRUE FALSE ORDER BY GROUP HAVING LIMIT OFFSET DISTINCT UNION ALL CASE WHEN THEN ELSE END PRIMARY KEY FOREIGN REFERENCES UNIQUE DEFAULT CHECK CONSTRAINT BEGIN COMMIT ROLLBACK WITH RECURSIVE',
    ),
    types: wordSet('INT INTEGER BIGINT SMALLINT VARCHAR CHAR TEXT BOOLEAN BOOL DATE TIMESTAMP FLOAT DOUBLE DECIMAL NUMERIC JSON JSONB UUID'),
    lineComment: '--',
    blockComment: true,
    singleQuoteString: true,
    sqlMode: true,
  },
  bash: {
    keywords: wordSet(
      'if then else elif fi case esac for select while until do done in function time coproc export local readonly declare unset return exit break continue shift trap eval exec source echo printf cd pwd ls rm cp mv mkdir chmod grep sed awk curl git',
    ),
    types: wordSet('true false'),
    hashComment: true,
    singleQuoteString: true,
    backtickString: true,
  },
};

function isIdentStart(ch: number): boolean {
  return (ch >= 65 && ch <= 90) || (ch >= 97 && ch <= 122) || ch === 95 || ch === 36;
}

function isIdentPart(ch: number): boolean {
  return isIdentStart(ch) || (ch >= 48 && ch <= 57);
}

function isDigit(ch: number): boolean {
  return ch >= 48 && ch <= 57;
}

function tokenizeJson(code: string): SyntaxTokenSpan[] {
  const tokens: SyntaxTokenSpan[] = [];
  const n = code.length;
  let i = 0;
  while (i < n) {
    const ch = code.charCodeAt(i);
    if (ch === 34) {
      const start = i++;
      while (i < n) {
        if (code.charCodeAt(i) === 92) {
          i += 2;
          continue;
        }
        if (code.charCodeAt(i) === 34) {
          i++;
          break;
        }
        i++;
      }
      // Look ahead past whitespace for ':' to distinguish object key vs string value
      let j = i;
      while (j < n && (code.charCodeAt(j) === 32 || code.charCodeAt(j) === 9)) j++;
      tokens.push({ start, end: i, kind: code.charCodeAt(j) === 58 ? 'property' : 'string' });
      continue;
    }
    if (isDigit(ch) || (ch === 45 && i + 1 < n && isDigit(code.charCodeAt(i + 1)))) {
      const start = i++;
      while (i < n && /[0-9.eE+-]/.test(code[i]!)) i++;
      tokens.push({ start, end: i, kind: 'number' });
      continue;
    }
    if (isIdentStart(ch)) {
      const start = i++;
      while (i < n && isIdentPart(code.charCodeAt(i))) i++;
      const word = code.slice(start, i);
      if (word === 'true' || word === 'false' || word === 'null') {
        tokens.push({ start, end: i, kind: 'keyword' });
      }
      continue;
    }
    if (ch === 123 || ch === 125 || ch === 91 || ch === 93 || ch === 58 || ch === 44) {
      tokens.push({ start: i, end: i + 1, kind: 'punctuation' });
    }
    i++;
  }
  return tokens;
}

function tokenizeHtml(code: string): SyntaxTokenSpan[] {
  const tokens: SyntaxTokenSpan[] = [];
  const n = code.length;
  let i = 0;
  while (i < n) {
    if (code.startsWith('<!--', i)) {
      const end = code.indexOf('-->', i + 4);
      const stop = end === -1 ? n : end + 3;
      tokens.push({ start: i, end: stop, kind: 'comment' });
      i = stop;
      continue;
    }
    if (code.charCodeAt(i) === 60) {
      const tagOpenEnd = i + 1 + (code.charCodeAt(i + 1) === 47 ? 1 : 0);
      tokens.push({ start: i, end: tagOpenEnd, kind: 'punctuation' });
      i = tagOpenEnd;
      const nameStart = i;
      while (i < n && /[A-Za-z0-9_:-]/.test(code[i]!)) i++;
      if (i > nameStart) tokens.push({ start: nameStart, end: i, kind: 'tag' });
      while (i < n && code.charCodeAt(i) !== 62) {
        const c = code.charCodeAt(i);
        if (c === 34 || c === 39) {
          const q = c;
          const s = i++;
          while (i < n && code.charCodeAt(i) !== q) i++;
          if (i < n) i++;
          tokens.push({ start: s, end: i, kind: 'string' });
          continue;
        }
        if (/[A-Za-z_:@-]/.test(code[i]!)) {
          const s = i++;
          while (i < n && /[A-Za-z0-9_:@.-]/.test(code[i]!)) i++;
          tokens.push({ start: s, end: i, kind: 'attr' });
          continue;
        }
        if (c === 47 || c === 61) {
          tokens.push({ start: i, end: i + 1, kind: 'punctuation' });
        }
        i++;
      }
      if (i < n && code.charCodeAt(i) === 62) {
        tokens.push({ start: i, end: i + 1, kind: 'punctuation' });
        i++;
      }
      continue;
    }
    i++;
  }
  return tokens;
}

function tokenizeCss(code: string): SyntaxTokenSpan[] {
  const tokens: SyntaxTokenSpan[] = [];
  const n = code.length;
  let i = 0;
  let inBlock = false;
  while (i < n) {
    if (code.startsWith('/*', i)) {
      const end = code.indexOf('*/', i + 2);
      const stop = end === -1 ? n : end + 2;
      tokens.push({ start: i, end: stop, kind: 'comment' });
      i = stop;
      continue;
    }
    const ch = code.charCodeAt(i);
    if (ch === 123) {
      inBlock = true;
      tokens.push({ start: i, end: i + 1, kind: 'punctuation' });
      i++;
      continue;
    }
    if (ch === 125) {
      inBlock = false;
      tokens.push({ start: i, end: i + 1, kind: 'punctuation' });
      i++;
      continue;
    }
    if (ch === 34 || ch === 39) {
      const q = ch;
      const s = i++;
      while (i < n && code.charCodeAt(i) !== q) {
        if (code.charCodeAt(i) === 92) i++;
        i++;
      }
      if (i < n) i++;
      tokens.push({ start: s, end: i, kind: 'string' });
      continue;
    }
    if (ch === 64) {
      const s = i++;
      while (i < n && /[A-Za-z0-9_-]/.test(code[i]!)) i++;
      tokens.push({ start: s, end: i, kind: 'keyword' });
      continue;
    }
    if (ch === 35 && i + 1 < n && /[0-9A-Fa-f]/.test(code[i + 1]!)) {
      const s = i++;
      while (i < n && /[0-9A-Fa-f]/.test(code[i]!)) i++;
      tokens.push({ start: s, end: i, kind: 'number' });
      continue;
    }
    if (isDigit(ch)) {
      const s = i++;
      while (i < n && /[0-9.a-zA-Z%]/.test(code[i]!)) i++;
      tokens.push({ start: s, end: i, kind: 'number' });
      continue;
    }
    if (/[A-Za-z_-]/.test(code[i]!)) {
      const s = i++;
      while (i < n && /[A-Za-z0-9_-]/.test(code[i]!)) i++;
      let j = i;
      while (j < n && (code.charCodeAt(j) === 32 || code.charCodeAt(j) === 9)) j++;
      if (inBlock && code.charCodeAt(j) === 58) {
        tokens.push({ start: s, end: i, kind: 'property' });
      } else if (!inBlock) {
        tokens.push({ start: s, end: i, kind: 'tag' });
      } else if (code.charCodeAt(i) === 40) {
        tokens.push({ start: s, end: i, kind: 'function' });
      }
      continue;
    }
    i++;
  }
  return tokens;
}

function tokenizeYaml(code: string): SyntaxTokenSpan[] {
  const tokens: SyntaxTokenSpan[] = [];
  const lines = code.split('\n');
  let offset = 0;
  for (const line of lines) {
    const trimmed = line.trimStart();
    const lead = line.length - trimmed.length;
    if (trimmed.startsWith('#')) {
      tokens.push({ start: offset + lead, end: offset + line.length, kind: 'comment' });
    } else {
      const colonIdx = line.indexOf(':');
      if (colonIdx > lead) {
        tokens.push({ start: offset + lead, end: offset + colonIdx, kind: 'property' });
        const valRaw = line.slice(colonIdx + 1);
        const valLead = valRaw.length - valRaw.trimStart().length;
        const val = valRaw.trim();
        const valStart = offset + colonIdx + 1 + valLead;
        if (val === 'true' || val === 'false' || val === 'null') {
          tokens.push({ start: valStart, end: valStart + val.length, kind: 'keyword' });
        } else if (/^-?\d+(?:\.\d+)?$/.test(val)) {
          tokens.push({ start: valStart, end: valStart + val.length, kind: 'number' });
        } else if (val.length > 0 && !val.startsWith('#')) {
          tokens.push({ start: valStart, end: valStart + val.length, kind: 'string' });
        }
      }
    }
    offset += line.length + 1;
  }
  return tokens;
}

function tokenizeMarkdown(code: string): SyntaxTokenSpan[] {
  const tokens: SyntaxTokenSpan[] = [];
  const lines = code.split('\n');
  let offset = 0;
  for (const line of lines) {
    if (/^#{1,6}\s/.test(line)) {
      tokens.push({ start: offset, end: offset + line.length, kind: 'keyword' });
    } else if (/^\s*>\s/.test(line)) {
      tokens.push({ start: offset, end: offset + line.length, kind: 'comment' });
    } else {
      let i = 0;
      while (i < line.length) {
        if (line[i] === '`') {
          const end = line.indexOf('`', i + 1);
          if (end > i) {
            tokens.push({ start: offset + i, end: offset + end + 1, kind: 'string' });
            i = end + 1;
            continue;
          }
        }
        i++;
      }
    }
    offset += line.length + 1;
  }
  return tokens;
}

/**
 * Tokenizes source code into non-overlapping sorted UTF-16 `SyntaxTokenSpan`s.
 */
export function tokenizeCode(code: string, language: string): readonly SyntaxTokenSpan[] {
  if (!code || code.length === 0 || code.length > MAX_HIGHLIGHT_CHARS) return [];
  const lang = language.trim().toLowerCase();
  if (lang === 'plain' || lang === 'text' || lang === '') return [];
  if (lang === 'json') return tokenizeJson(code);
  if (lang === 'html' || lang === 'xml') return tokenizeHtml(code);
  if (lang === 'css') return tokenizeCss(code);
  if (lang === 'yaml' || lang === 'yml') return tokenizeYaml(code);
  if (lang === 'markdown' || lang === 'md') return tokenizeMarkdown(code);

  const grammar = GRAMMARS[lang] ?? GRAMMARS.typescript!;
  const tokens: SyntaxTokenSpan[] = [];
  const n = code.length;
  let i = 0;

  while (i < n) {
    const ch = code.charCodeAt(i);

    // Line comments
    if (grammar.lineComment && code.startsWith(grammar.lineComment, i)) {
      const start = i;
      const nl = code.indexOf('\n', i);
      i = nl === -1 ? n : nl;
      tokens.push({ start, end: i, kind: 'comment' });
      continue;
    }
    if (grammar.hashComment && ch === 35) {
      const start = i;
      const nl = code.indexOf('\n', i);
      i = nl === -1 ? n : nl;
      tokens.push({ start, end: i, kind: 'comment' });
      continue;
    }

    // Block comments /* ... */
    if (grammar.blockComment && ch === 47 && code.charCodeAt(i + 1) === 42) {
      const start = i;
      const end = code.indexOf('*/', i + 2);
      i = end === -1 ? n : end + 2;
      tokens.push({ start, end: i, kind: 'comment' });
      continue;
    }

    // C/C++ preprocessor directives (#include, #define)
    if ((lang === 'c' || lang === 'cpp') && ch === 35) {
      const start = i++;
      while (i < n && isIdentPart(code.charCodeAt(i))) i++;
      tokens.push({ start, end: i, kind: 'macro' });
      continue;
    }

    // Strings ("...", '...', `...`)
    if (
      ch === 34 ||
      (grammar.singleQuoteString && ch === 39) ||
      (grammar.backtickString && ch === 96)
    ) {
      const quote = ch;
      const start = i++;
      while (i < n) {
        const c = code.charCodeAt(i);
        if (c === 92) {
          i += 2;
          continue;
        }
        if (c === quote) {
          i++;
          break;
        }
        if (quote !== 96 && c === 10) break;
        i++;
      }
      tokens.push({ start, end: i, kind: 'string' });
      continue;
    }

    // Numbers (hex, binary, floats, ints)
    if (isDigit(ch)) {
      const start = i++;
      if (ch === 48 && (code.charCodeAt(i) === 120 || code.charCodeAt(i) === 88)) {
        i++;
        while (i < n && /[0-9a-fA-F_]/.test(code[i]!)) i++;
      } else {
        while (i < n && /[0-9._eE]/.test(code[i]!)) i++;
      }
      tokens.push({ start, end: i, kind: 'number' });
      continue;
    }

    // Identifiers, keywords, types, Rust macros, function calls
    if (isIdentStart(ch)) {
      const start = i++;
      while (i < n && isIdentPart(code.charCodeAt(i))) i++;
      const word = code.slice(start, i);
      if (grammar.rustMacros && code.charCodeAt(i) === 33) {
        i++;
        tokens.push({ start, end: i, kind: 'macro' });
        continue;
      }
      const lookup = grammar.sqlMode ? word.toUpperCase() : word;
      if (grammar.keywords.has(lookup)) {
        tokens.push({ start, end: i, kind: 'keyword' });
      } else if (grammar.types.has(lookup) || (word.length > 1 && word.charCodeAt(0) >= 65 && word.charCodeAt(0) <= 90 && /[a-z]/.test(word))) {
        tokens.push({ start, end: i, kind: 'type' });
      } else if (code.charCodeAt(i) === 40) {
        tokens.push({ start, end: i, kind: 'function' });
      }
      continue;
    }

    // Operators
    if ('=+-*/%<>!&|^~?:'.includes(code[i]!)) {
      const start = i++;
      while (i < n && '=<>!&|+-*/?:'.includes(code[i]!) && i - start < 3) i++;
      tokens.push({ start, end: i, kind: 'operator' });
      continue;
    }

    i++;
  }
  return tokens;
}

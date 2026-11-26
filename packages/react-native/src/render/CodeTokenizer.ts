import { CODE_KEYWORDS as KEYWORDS } from '../constants/editor';

export type CodeTokenKind = 'plain' | 'keyword' | 'string' | 'comment' | 'number';

export interface CodeToken {
  readonly kind: CodeTokenKind;
  readonly text: string;
}


/**
 * Pure-JS non-blocking incremental code tokenizer (`RND-002`): tokenizes up to `maxLinesPerChunk`
 * per idle pass so large `core.code` blocks never freeze initial mount or typing frames.
 */
export function tokenizeCodeChunk(
  source: string,
  startLine: number,
  maxLinesPerChunk = 40,
): { lines: CodeToken[][]; nextLine: number; done: boolean } {
  const allLines = source.split('\n');
  const endLine = Math.min(allLines.length, startLine + maxLinesPerChunk);
  const lines: CodeToken[][] = [];

  for (let l = startLine; l < endLine; l++) {
    lines.push(tokenizeSingleLine(allLines[l] ?? ''));
  }

  return {
    lines,
    nextLine: endLine,
    done: endLine >= allLines.length,
  };
}

function tokenizeSingleLine(line: string): CodeToken[] {
  const tokens: CodeToken[] = [];
  let i = 0;
  while (i < line.length) {
    if (line[i] === '/' && line[i + 1] === '/') {
      tokens.push({ kind: 'comment', text: line.slice(i) });
      break;
    }
    const ch = line[i]!;
    if (ch === '"' || ch === '\'') {
      const quote = ch;
      let j = i + 1;
      while (j < line.length) {
        if (line[j] === '\\') {
          j += 2;
          continue;
        }
        if (line[j] === quote) {
          j += 1;
          break;
        }
        j += 1;
      }
      tokens.push({ kind: 'string', text: line.slice(i, j) });
      i = j;
      continue;
    }
    if (/[0-9]/.test(ch)) {
      let j = i + 1;
      while (j < line.length && /[0-9._a-fA-Fx]/.test(line[j]!)) j += 1;
      tokens.push({ kind: 'number', text: line.slice(i, j) });
      i = j;
      continue;
    }
    if (/[a-zA-Z_]/.test(ch)) {
      let j = i + 1;
      while (j < line.length && /[a-zA-Z0-9_]/.test(line[j]!)) j += 1;
      const word = line.slice(i, j);
      tokens.push({ kind: KEYWORDS.has(word) ? 'keyword' : 'plain', text: word });
      i = j;
      continue;
    }
    let j = i + 1;
    while (j < line.length && !/[a-zA-Z0-9_"'/]/.test(line[j]!)) {
      j += 1;
    }
    tokens.push({ kind: 'plain', text: line.slice(i, j) });
    i = j;
  }
  return tokens;
}

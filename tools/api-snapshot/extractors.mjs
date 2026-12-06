import { execFileSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

export const EXTRACTOR_VERSION = '1.0.0';

function walkFiles(dir, ext, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walkFiles(full, ext, out);
    else if (entry.name.endsWith(ext)) out.push(full);
  }
  return out.sort();
}

function collapseWs(s) {
  return s.replace(/\s+/g, ' ').trim();
}

export function computeSurfaceSha256(symbols) {
  const canonical = JSON.stringify(
    symbols.map((s) => ({
      deprecated: s.deprecated,
      deprecationNote: s.deprecationNote ?? null,
      kind: s.kind,
      members: s.members,
      signature: s.signature,
      symbol: s.symbol,
      tier: s.tier,
    })),
  );
  return crypto.createHash('sha256').update(canonical, 'utf8').digest('hex');
}

function resolveTscBin() {
  const candidates = [
    process.env.TSC_BIN,
    path.join(os.homedir(), '.local/share/pnpm/tsc'),
    '/usr/bin/tsc',
    '/usr/local/bin/tsc',
  ].filter(Boolean);
  for (const c of candidates) {
    if (fs.existsSync(c)) return c;
  }
  return 'tsc';
}

// ---------------------------------------------------------------------------
// 1. Rust Public Surface Extractor (`crates/ravz-api`)
// ---------------------------------------------------------------------------

function indexRustDefinitions(dirs) {
  const defs = new Map();
  for (const dir of dirs) {
    for (const file of walkFiles(dir, '.rs')) {
      const src = fs.readFileSync(file, 'utf8');
      const lines = src.split('\n');
      for (let i = 0; i < lines.length; i++) {
        const line = lines[i].trim();
        let m = line.match(/^pub\s+(const|struct|enum|trait|fn|type)\s+([A-Za-z0-9_]+)/);
        if (!m) continue;
        const rawKind = m[1];
        const name = m[2];
        const kind = rawKind === 'fn' ? 'function' : rawKind;

        // Collect signature up to `{` or `;`
        let sigBuf = line;
        let j = i + 1;
        while (j < lines.length && !sigBuf.includes('{') && !sigBuf.includes(';')) {
          sigBuf += ' ' + lines[j].trim();
          j++;
        }
        const sigHead = collapseWs(sigBuf.split('{')[0].split('=')[0].replace(/;$/, ''));

        // Collect public members inside body or `impl Name` blocks
        const members = [];
        if (sigBuf.includes('{') && (kind === 'struct' || kind === 'enum' || kind === 'trait')) {
          let depth = 0;
          let started = false;
          for (let k = i; k < lines.length; k++) {
            const l = lines[k];
            for (const ch of l) {
              if (ch === '{') {
                depth++;
                started = true;
              } else if (ch === '}') {
                depth--;
              }
            }
            if (started && depth === 1 && k > i) {
              const trimmed = l.trim();
              if (
                !trimmed ||
                trimmed.startsWith('//') ||
                trimmed.startsWith('#[') ||
                trimmed === '}'
              ) {
                continue;
              }
              if (kind === 'struct' && trimmed.startsWith('pub ')) {
                members.push(collapseWs(trimmed.replace(/,$/, '')));
              } else if (kind === 'enum' && /^[A-Z][A-Za-z0-9_]*/.test(trimmed)) {
                members.push(trimmed.match(/^([A-Z][A-Za-z0-9_]*)/)[1]);
              } else if (kind === 'trait' && trimmed.startsWith('fn ')) {
                members.push(collapseWs(trimmed.split('{')[0].replace(/;$/, '')));
              }
            }
            if (started && depth <= 0) break;
          }
        }
        if (!defs.has(name)) {
          defs.set(name, { kind, signature: sigHead, members });
        }
      }

      // Also collect inherent `impl Name { pub fn ... }` methods
      const implRegex = /impl(?:\s*<[^>]+>)?\s+([A-Z][A-Za-z0-9_]*)\s*\{/g;
      let im;
      while ((im = implRegex.exec(src)) !== null) {
        const typeName = im[1];
        const startIdx = im.index;
        let depth = 0;
        let endIdx = src.length;
        for (let pos = startIdx; pos < src.length; pos++) {
          if (src[pos] === '{') depth++;
          else if (src[pos] === '}') {
            depth--;
            if (depth === 0) {
              endIdx = pos;
              break;
            }
          }
        }
        const block = src.slice(startIdx, endIdx);
        const fnMatches = block.matchAll(
          /(?:^|\n)\s*pub\s+(?:const\s+)?fn\s+([a-zA-Z0-9_]+)\s*\(([^)]*)\)(?:\s*->\s*([^\{;]+))?/g,
        );
        const rec = defs.get(typeName);
        if (rec) {
          for (const fm of fnMatches) {
            const ret = fm[3] ? ` -> ${collapseWs(fm[3])}` : '';
            const mSig = `pub fn ${fm[1]}(${collapseWs(fm[2])})${ret}`;
            if (!rec.members.includes(mSig)) rec.members.push(mSig);
          }
        }
      }
    }
  }
  return defs;
}

export function extractRustSurface(rootDir) {
  const libPath = path.join(rootDir, 'crates/ravz-api/src/lib.rs');
  const libSrc = fs.readFileSync(libPath, 'utf8');
  const defs = indexRustDefinitions([
    path.join(rootDir, 'crates/ravz-api/src'),
    path.join(rootDir, 'crates/ravz-extension/src'),
  ]);

  // Parse EXPORT_MANIFEST in lib.rs
  const manifestTiers = new Map();
  const entryRe =
    /ExportEntry\s*\{\s*symbol:\s*"([^"]+)",\s*tier:\s*ExportTier::(Stable|Experimental|Internal)\s*,?\s*\}/g;
  let em;
  while ((em = entryRe.exec(libSrc)) !== null) {
    manifestTiers.set(em[1], em[2].toLowerCase());
  }

  // Walk statements in lib.rs ignoring `#[cfg(any(test, feature = "testing"))]`
  const lines = libSrc.split('\n');
  const symbols = [];
  let pendingTier = null;
  let pendingDeprecated = false;
  let pendingDepNote = null;
  let skipNextItem = false;

  for (let i = 0; i < lines.length; i++) {
    const t = lines[i].trim();
    if (!t) {
      pendingTier = null;
      pendingDeprecated = false;
      pendingDepNote = null;
      skipNextItem = false;
      continue;
    }
    const tierComment = t.match(/^\/\/\/\s*@tier\s+(stable|experimental|internal)\b/);
    if (tierComment) {
      pendingTier = tierComment[1];
      continue;
    }
    if (t.startsWith('#[cfg(any(test') || t.startsWith('#[cfg(test')) {
      skipNextItem = true;
      continue;
    }
    const depAttr = t.match(/^#\[deprecated(?:\((.*)\))?\]/);
    if (depAttr) {
      pendingDeprecated = true;
      const noteMatch = (depAttr[1] ?? '').match(/note\s*=\s*"([^"]+)"/);
      pendingDepNote = noteMatch ? noteMatch[1] : 'deprecated';
      continue;
    }
    if (t.startsWith('//') || t.startsWith('#[') || t.startsWith('#![')) {
      continue;
    }
    if (t.startsWith('pub(crate)')) {
      pendingTier = null;
      pendingDeprecated = false;
      pendingDepNote = null;
      skipNextItem = false;
      continue;
    }

    // Collect full pub statement (`pub use` until `;`, item declarations until `;` or `{`)
    if (t.startsWith('pub ')) {
      let stmt = t;
      const isPubUse = /^pub\s+use\b/.test(t);
      while (
        i + 1 < lines.length &&
        !stmt.includes(';') &&
        (isPubUse || !stmt.includes('{'))
      ) {
        i++;
        stmt += ' ' + lines[i].trim();
      }
      if (skipNextItem) {
        if (!isPubUse && stmt.includes('{')) {
          let depth = (stmt.match(/\{/g) ?? []).length - (stmt.match(/\}/g) ?? []).length;
          while (depth > 0 && i + 1 < lines.length) {
            i++;
            depth += (lines[i].match(/\{/g) ?? []).length - (lines[i].match(/\}/g) ?? []).length;
          }
        }
        skipNextItem = false;
        pendingTier = null;
        pendingDeprecated = false;
        pendingDepNote = null;
        continue;
      }

      const useGroup = stmt.match(/^pub\s+use\s+[a-zA-Z0-9_:]+::\{([^}]+)\}\s*;/);
      const useSingle = stmt.match(/^pub\s+use\s+[a-zA-Z0-9_:]+::([A-Za-z0-9_]+)\s*;/);
      const pubMod = stmt.match(/^pub\s+mod\s+([a-zA-Z0-9_]+)/);
      const pubDirect = stmt.match(/^pub\s+(const|struct|enum|trait|fn|type)\s+([A-Za-z0-9_]+)/);

      const exportedNames = [];
      if (useGroup) {
        for (const raw of useGroup[1].split(',')) {
          const clean = raw.trim();
          if (clean) exportedNames.push({ name: clean, fallbackKind: 'type' });
        }
      } else if (useSingle) {
        exportedNames.push({ name: useSingle[1], fallbackKind: 'type' });
      } else if (pubMod) {
        exportedNames.push({
          name: pubMod[1],
          fallbackKind: 'module',
          overrideSig: `pub mod ${pubMod[1]}`,
        });
      } else if (pubDirect) {
        exportedNames.push({
          name: pubDirect[2],
          fallbackKind: pubDirect[1] === 'fn' ? 'function' : pubDirect[1],
        });
      }

      for (const item of exportedNames) {
        const def = defs.get(item.name);
        const kind = item.overrideSig ? 'module' : (def?.kind ?? item.fallbackKind);
        const signature = item.overrideSig ?? def?.signature ?? `pub ${kind} ${item.name}`;
        const members = [...(def?.members ?? [])].sort();
        symbols.push({
          symbol: item.name,
          kind,
          sourceTier: pendingTier,
          manifestTier: manifestTiers.get(item.name) ?? null,
          tier: pendingTier ?? manifestTiers.get(item.name) ?? 'unannotated',
          deprecated: pendingDeprecated,
          deprecationNote: pendingDepNote,
          signature,
          members,
        });
      }

      if (!isPubUse && stmt.includes('{')) {
        let depth = (stmt.match(/\{/g) ?? []).length - (stmt.match(/\}/g) ?? []).length;
        while (depth > 0 && i + 1 < lines.length) {
          i++;
          depth += (lines[i].match(/\{/g) ?? []).length - (lines[i].match(/\}/g) ?? []).length;
        }
      }
      pendingTier = null;
      pendingDeprecated = false;
      pendingDepNote = null;
    }
  }

  symbols.sort((a, b) => a.symbol.localeCompare(b.symbol));
  return {
    language: 'rust',
    package: 'ravz-api',
    symbols,
  };
}

// ---------------------------------------------------------------------------
// 2. TypeScript Public Surface Extractor (`@ravz/core` via `tsc --declaration`)
// ---------------------------------------------------------------------------

export function extractTypeScriptSurface(rootDir, tiersLookup = null) {
  const tmpOut = fs.mkdtempSync(path.join(os.tmpdir(), 'ravz-ts-api-'));
  try {
    const tscBin = resolveTscBin();
    const coreDir = path.join(rootDir, 'packages/core');
    const declOut = path.join(tmpOut, 'decl');
    const tmpCfgPath = path.join(tmpOut, 'tsconfig.extract.json');
    fs.writeFileSync(
      tmpCfgPath,
      JSON.stringify({
        extends: path.join(coreDir, 'tsconfig.json'),
        compilerOptions: {
          rootDir: path.join(rootDir, 'packages'),
          outDir: declOut,
          noEmit: false,
          declaration: true,
          emitDeclarationOnly: true,
          declarationMap: false,
          sourceMap: false,
          baseUrl: coreDir,
          paths: {
            '@ravz/wasm': ['../wasm/src/index.ts'],
          },
        },
        include: [path.join(coreDir, 'src/**/*.ts')],
      }),
      'utf8',
    );
    execFileSync(tscBin, ['-p', tmpCfgPath], { cwd: coreDir, stdio: 'pipe' });

    // Walk `.d.ts` files transitively reachable from `core/src/index.d.ts` (proving neither `./internal/*`
    // nor any external/@ravz/wasm package is reachable from the public declaration graph!)
    const coreDeclRoot = path.join(declOut, 'core/src');
    const entryDts = path.join(coreDeclRoot, 'index.d.ts');
    const visitedDts = new Set();
    const queue = [entryDts];
    const dtsFiles = [];
    const externalTypeImports = [];

    while (queue.length > 0) {
      const cur = queue.shift();
      if (!cur || visitedDts.has(cur) || !fs.existsSync(cur)) continue;
      visitedDts.add(cur);
      dtsFiles.push(cur);
      const relCur = path.relative(coreDeclRoot, cur).replace(/\\/g, '/');
      if (relCur.startsWith('internal/') || relCur.includes('/internal/')) {
        externalTypeImports.push({
          file: relCur,
          specifier: `./${relCur}`,
          names: ['internal_declaration_reachable_from_public_index'],
        });
      }
      const srcContent = fs.readFileSync(cur, 'utf8');
      for (const specMatch of srcContent.matchAll(/\bfrom\s+['"]([^'"]+)['"]/g)) {
        const spec = specMatch[1];
        if (spec.startsWith('.')) {
          const base = path.resolve(path.dirname(cur), spec.replace(/\.js$/, ''));
          const cand1 = `${base}.d.ts`;
          const cand2 = path.join(base, 'index.d.ts');
          if (fs.existsSync(cand1)) queue.push(cand1);
          else if (fs.existsSync(cand2)) queue.push(cand2);
        } else {
          externalTypeImports.push({
            file: relCur,
            specifier: spec,
            names: [spec],
          });
        }
      }
    }
    dtsFiles.sort();

    const declMap = new Map();

    for (const f of dtsFiles) {
      const content = fs.readFileSync(f, 'utf8');

      const lines = content.split('\n');
      let jsdocBuf = '';
      for (let i = 0; i < lines.length; i++) {
        const raw = lines[i];
        const t = raw.trim();
        if (t.startsWith('/**')) {
          jsdocBuf = t;
          while (i + 1 < lines.length && !jsdocBuf.includes('*/')) {
            i++;
            jsdocBuf += ' ' + lines[i].trim();
          }
          continue;
        }
        const dm = t.match(
          /^export\s+(?:declare\s+)?(const|function|class|interface|type|enum)\s+([A-Za-z0-9_]+)/,
        );
        if (!dm) {
          if (t && !t.startsWith('//') && !t.startsWith('*')) jsdocBuf = '';
          continue;
        }
        const kind = dm[1];
        const name = dm[2];
        const depMatch = jsdocBuf.match(/@deprecated\s*([^*]*)/);
        const deprecated = Boolean(depMatch);
        const deprecationNote = depMatch ? collapseWs(depMatch[1]) || 'deprecated' : null;
        jsdocBuf = '';

        let block = raw;
        if (raw.includes('{') && !raw.includes('}')) {
          let depth = (raw.match(/\{/g) ?? []).length - (raw.match(/\}/g) ?? []).length;
          while (depth > 0 && i + 1 < lines.length) {
            i++;
            block += '\n' + lines[i];
            depth += (lines[i].match(/\{/g) ?? []).length - (lines[i].match(/\}/g) ?? []).length;
          }
        } else {
          while (!block.trim().endsWith(';') && !block.trim().endsWith('}') && i + 1 < lines.length) {
            i++;
            block += '\n' + lines[i];
          }
        }

        const members = [];
        let signature = collapseWs(block);
        if (kind === 'interface' || kind === 'class') {
          const head = collapseWs(block.split('{')[0]);
          signature = head;
          for (const bl of block.split('\n').slice(1, -1)) {
            const bt = bl.trim();
            if (
              !bt ||
              bt.startsWith('/**') ||
              bt.startsWith('*') ||
              bt.startsWith('//') ||
              bt.startsWith('private ')
            ) {
              continue;
            }
            members.push(collapseWs(bt.replace(/;$/, '')));
          }
        } else if (kind === 'type' && name === 'RegisteredErrorCode') {
          const count = (block.match(/\| '/g) ?? []).length;
          signature = `export type RegisteredErrorCode = /* ${count} registered error code literals */`;
        } else {
          signature = collapseWs(block.replace(/;$/, ''));
        }

        declMap.set(name, {
          kind,
          deprecated,
          deprecationNote,
          signature,
          members: members.sort(),
        });
      }
    }

    // Parse packages/core/src/index.ts to get exact public entrypoint export list + CORE_EXPORT_MANIFEST
    const indexSrc = fs.readFileSync(path.join(coreDir, 'src/index.ts'), 'utf8');
    const coreManifestTiers = new Map();
    for (const cm of indexSrc.matchAll(
      /\{\s*symbol:\s*'([^']+)',\s*tier:\s*'(stable|experimental|internal)'\s*\}/g,
    )) {
      coreManifestTiers.set(cm[1], cm[2]);
    }

    const exportedNames = new Set();
    for (const grp of indexSrc.matchAll(/export\s+(?:type\s+)?\{([^}]+)\}\s+from\s+'[^']+'/g)) {
      for (const item of grp[1].split(',')) {
        const cleaned = item.trim().replace(/^type\s+/, '').trim();
        if (cleaned) exportedNames.add(cleaned);
      }
    }
    for (const direct of indexSrc.matchAll(
      /export\s+(?:const|type|interface|class|function)\s+([A-Za-z0-9_]+)/g,
    )) {
      exportedNames.add(direct[1]);
    }

    const symbols = [];
    for (const name of [...exportedNames].sort()) {
      const d = declMap.get(name);
      if (!d) {
        throw new Error(`TypeScript symbol '${name}' exported from index.ts missing from emitted .d.ts`);
      }
      const tierFromManifest = coreManifestTiers.get(name) ?? null;
      const tierFromRegistry = tiersLookup?.get(name) ?? null;
      symbols.push({
        symbol: name,
        kind: d.kind,
        manifestTier: tierFromManifest,
        tier: tierFromManifest ?? tierFromRegistry ?? 'unannotated',
        deprecated: d.deprecated,
        deprecationNote: d.deprecationNote,
        signature: d.signature,
        members: d.members,
      });
    }

    return {
      language: 'typescript',
      package: '@ravz/core',
      symbols,
      externalTypeImports,
    };
  } finally {
    fs.rmSync(tmpOut, { recursive: true, force: true });
  }
}

// ---------------------------------------------------------------------------
// 3. Swift Public Surface Extractor (`RavzCore`)
// ---------------------------------------------------------------------------

export function extractSwiftSurface(rootDir) {
  const files = walkFiles(path.join(rootDir, 'native/ios/Sources/RavzCore'), '.swift');
  const symbols = [];

  for (const file of files) {
    const src = fs.readFileSync(file, 'utf8');
    const fileTierMatch = src.match(/\/\/\s*@file-tier\s+(stable|experimental|internal)\b/);
    const defaultFileTier = fileTierMatch ? fileTierMatch[1] : null;
    const lines = src.split('\n');
    let pendingTier = null;
    let pendingDeprecated = false;
    let pendingDepNote = null;

    for (let i = 0; i < lines.length; i++) {
      const t = lines[i].trim();
      const tm = t.match(/^\/\/\/\s*@tier\s+(stable|experimental|internal)\b/);
      if (tm) {
        pendingTier = tm[1];
        continue;
      }
      const dm = t.match(/^@available\(\*,\s*deprecated(?:,\s*message:\s*"([^"]*)")?/);
      if (dm) {
        pendingDeprecated = true;
        pendingDepNote = dm[1] || 'deprecated';
        continue;
      }
      if (t.startsWith('//') || t.startsWith('@')) continue;

      const pubMatch = t.match(
        /^public\s+(?:final\s+)?(enum|struct|class|protocol|func)\s+([A-Za-z0-9_]+)/,
      );
      if (!pubMatch) {
        if (t) {
          pendingTier = null;
          pendingDeprecated = false;
          pendingDepNote = null;
        }
        continue;
      }

      const rawKind = pubMatch[1];
      const kind = rawKind === 'func' ? 'function' : rawKind;
      const name = pubMatch[2];
      const head = collapseWs(t.split('{')[0]);
      const members = [];

      if (t.includes('{')) {
        let depth = (t.match(/\{/g) ?? []).length - (t.match(/\}/g) ?? []).length;
        while (depth > 0 && i + 1 < lines.length) {
          i++;
          const bl = lines[i].trim();
          depth += (bl.match(/\{/g) ?? []).length - (bl.match(/\}/g) ?? []).length;
          if (depth >= 1) {
            if (bl.startsWith('public ')) {
              members.push(collapseWs(bl.split('{')[0].split('=')[0]));
            } else if (kind === 'enum' && bl.startsWith('case ')) {
              if (name !== 'RavzRegisteredErrorCode') {
                members.push(collapseWs(bl.split('=')[0]));
              }
            }
          }
        }
        if (name === 'RavzRegisteredErrorCode') {
          const caseCount = (src.match(/^\s*case\s+[a-zA-Z0-9_]+\s*=/gm) ?? []).length;
          members.push(`/* ${caseCount} registered error cases */`);
        }
      }

      const resolvedTier = pendingTier ?? defaultFileTier ?? 'unannotated';
      symbols.push({
        symbol: name,
        kind,
        sourceTier: resolvedTier === 'unannotated' ? null : resolvedTier,
        tier: resolvedTier,
        deprecated: pendingDeprecated,
        deprecationNote: pendingDepNote,
        signature: head,
        members: members.sort(),
      });
      pendingTier = null;
      pendingDeprecated = false;
      pendingDepNote = null;
    }
  }

  symbols.sort((a, b) => a.symbol.localeCompare(b.symbol));
  return {
    language: 'swift',
    package: 'RavzCore',
    symbols,
  };
}

// ---------------------------------------------------------------------------
// 4. Kotlin Public Surface Extractor (`dev.ravz.core`)
// ---------------------------------------------------------------------------

export function extractKotlinSurface(rootDir) {
  const files = walkFiles(
    path.join(rootDir, 'native/android/ravz-core/src/main/kotlin'),
    '.kt',
  );
  const symbols = [];

  for (const file of files) {
    const src = fs.readFileSync(file, 'utf8');
    const fileTierMatch = src.match(/\/\/\s*@file-tier\s+(stable|experimental|internal)\b/);
    const defaultFileTier = fileTierMatch ? fileTierMatch[1] : null;
    const lines = src.split('\n');
    let pendingTier = null;
    let pendingDeprecated = false;
    let pendingDepNote = null;

    for (let i = 0; i < lines.length; i++) {
      const t = lines[i].trim();
      const tm = t.match(/@tier\s+(stable|experimental|internal)\b/);
      if (tm) {
        pendingTier = tm[1];
        continue;
      }
      const dm = t.match(/^@Deprecated\(\s*"([^"]*)"/);
      if (dm) {
        pendingDeprecated = true;
        pendingDepNote = dm[1] || 'deprecated';
        continue;
      }
      if (t.startsWith('//') || t.startsWith('/*') || t.startsWith('*') || t.startsWith('@')) {
        continue;
      }
      if (t.startsWith('internal ') || t.startsWith('private ')) {
        // Skip entire internal/private top-level block
        if (t.includes('{')) {
          let depth = (t.match(/\{/g) ?? []).length - (t.match(/\}/g) ?? []).length;
          while (depth > 0 && i + 1 < lines.length) {
            i++;
            depth += (lines[i].match(/\{/g) ?? []).length - (lines[i].match(/\}/g) ?? []).length;
          }
        }
        pendingTier = null;
        pendingDeprecated = false;
        pendingDepNote = null;
        continue;
      }

      const km = t.match(/^(?:data\s+|enum\s+)?(class|object|interface|fun)\s+([A-Za-z0-9_]+)/);
      if (!km) continue;

      const rawKind = t.startsWith('enum class')
        ? 'enum'
        : km[1] === 'fun'
          ? 'function'
          : km[1];
      const name = km[2];

      let header = t;
      while (!header.includes('{') && i + 1 < lines.length && header.endsWith(',')) {
        i++;
        header += ' ' + lines[i].trim();
      }
      if (header.includes('(') && !header.includes(')')) {
        while (!header.includes(')') && i + 1 < lines.length) {
          i++;
          header += ' ' + lines[i].trim();
        }
      }
      const sig = collapseWs(header.split('{')[0]);
      const members = [];

      if (header.includes('{') || (i + 1 < lines.length && lines[i + 1].trim().startsWith('{'))) {
        if (!header.includes('{')) {
          i++;
          header += ' ' + lines[i].trim();
        }
        let depth = (header.match(/\{/g) ?? []).length - (header.match(/\}/g) ?? []).length;
        while (depth > 0 && i + 1 < lines.length) {
          i++;
          const bl = lines[i].trim();
          depth += (bl.match(/\{/g) ?? []).length - (bl.match(/\}/g) ?? []).length;
          if (depth >= 1) {
            if (bl.startsWith('private ') || bl.startsWith('internal ')) continue;
            if (/^(?:override\s+)?fun\s+[a-zA-Z0-9_]+/.test(bl) || /^(?:const\s+)?val\s+[a-zA-Z0-9_]+/.test(bl)) {
              members.push(collapseWs(bl.split('{')[0].split('=')[0]));
            }
          }
        }
      }

      const resolvedTier = pendingTier ?? defaultFileTier ?? 'unannotated';
      symbols.push({
        symbol: name,
        kind: rawKind,
        sourceTier: resolvedTier === 'unannotated' ? null : resolvedTier,
        tier: resolvedTier,
        deprecated: pendingDeprecated,
        deprecationNote: pendingDepNote,
        signature: sig,
        members: members.sort(),
      });
      pendingTier = null;
      pendingDeprecated = false;
      pendingDepNote = null;
    }
  }

  symbols.sort((a, b) => a.symbol.localeCompare(b.symbol));
  return {
    language: 'kotlin',
    package: 'dev.ravz.core',
    symbols,
  };
}

// ---------------------------------------------------------------------------
// 5. Dart Public Surface Extractor (`ravz_protocol_types`, Default-D2)
// ---------------------------------------------------------------------------

export function extractDartSurface(rootDir) {
  const dartFile = path.join(
    rootDir,
    'tools/codegen/generated/dart/ravz_protocol_types.dart',
  );
  const src = fs.readFileSync(dartFile, 'utf8');
  const fileTierMatch = src.match(/\/\/\s*@file-tier\s+(stable|experimental|internal)\b/);
  const defaultFileTier = fileTierMatch ? fileTierMatch[1] : null;
  const lines = src.split('\n');
  const symbols = [];
  let pendingTier = null;
  let pendingDeprecated = false;
  let pendingDepNote = null;

  for (let i = 0; i < lines.length; i++) {
    const t = lines[i].trim();
    const tm = t.match(/^\/\/\/\s*@tier\s+(stable|experimental|internal)\b/);
    if (tm) {
      pendingTier = tm[1];
      continue;
    }
    const dm = t.match(/^@Deprecated\(\s*'([^']*)'/);
    if (dm) {
      pendingDeprecated = true;
      pendingDepNote = dm[1] || 'deprecated';
      continue;
    }
    if (t.startsWith('//') || t.startsWith('library ')) continue;

    const cm = t.match(/^(class|enum)\s+([A-Za-z0-9_]+)/);
    const constM = t.match(/^const\s+([A-Za-z0-9_<>]+)\s+([a-zA-Z0-9_]+)\s*=/);
    if (!cm && !constM) continue;

    if (constM && !constM[2].startsWith('_')) {
      const resolvedTier = pendingTier ?? defaultFileTier ?? 'unannotated';
      symbols.push({
        symbol: constM[2],
        kind: 'const',
        sourceTier: resolvedTier === 'unannotated' ? null : resolvedTier,
        tier: resolvedTier,
        deprecated: pendingDeprecated,
        deprecationNote: pendingDepNote,
        signature: `const ${constM[1]} ${constM[2]}`,
        members: [],
      });
      while (!lines[i].includes(';') && i + 1 < lines.length) i++;
      pendingTier = null;
      pendingDeprecated = false;
      pendingDepNote = null;
      continue;
    }

    if (cm && !cm[2].startsWith('_')) {
      const kind = cm[1];
      const name = cm[2];
      const head = collapseWs(t.split('{')[0]);
      const members = [];
      let depth = (t.match(/\{/g) ?? []).length - (t.match(/\}/g) ?? []).length;
      while (depth > 0 && i + 1 < lines.length) {
        i++;
        const bl = lines[i].trim();
        depth += (bl.match(/\{/g) ?? []).length - (bl.match(/\}/g) ?? []).length;
        if (depth === 1 && bl && !bl.startsWith('//') && bl !== '}') {
          if (kind === 'enum' && /^[a-zA-Z0-9_]+[,;]/.test(bl)) {
            members.push(bl.replace(/[,;]$/, ''));
          } else if (
            kind === 'class' &&
            (/^(?:static\s+const|final)\s+/.test(bl) || /^[A-Za-z0-9_<>?]+\s+get\s+/.test(bl))
          ) {
            members.push(collapseWs(bl.split('=')[0].split('=>')[0].replace(/;$/, '')));
          }
        }
      }
      const resolvedTier = pendingTier ?? defaultFileTier ?? 'unannotated';
      symbols.push({
        symbol: name,
        kind,
        sourceTier: resolvedTier === 'unannotated' ? null : resolvedTier,
        tier: resolvedTier,
        deprecated: pendingDeprecated,
        deprecationNote: pendingDepNote,
        signature: head,
        members: members.sort(),
      });
      pendingTier = null;
      pendingDeprecated = false;
      pendingDepNote = null;
    }
  }

  symbols.sort((a, b) => a.symbol.localeCompare(b.symbol));
  return {
    language: 'dart',
    package: 'ravz_protocol_types',
    symbols,
  };
}

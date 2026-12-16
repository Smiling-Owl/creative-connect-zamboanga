import { describe, expect, it } from 'vitest';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const SRC = join(process.cwd(), 'src');

function sourceFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((entry) => {
    const path = join(dir, entry);
    if (statSync(path).isDirectory()) return sourceFiles(path);
    return /\.(ts|tsx)$/.test(entry) && !/\.test\.(ts|tsx)$/.test(entry) ? [path] : [];
  });
}

function importSpecifiers(source: string): string[] {
  return [...source.matchAll(/from\s+['"]([^'"]+)['"]/g)].map((match) => match[1]!);
}

describe('architecture boundaries', () => {
  it('keeps domain modules pure and independent of React, storage, browser globals, and ambient time', () => {
    const domainFiles = sourceFiles(join(SRC, 'domain'));
    expect(domainFiles.length).toBeGreaterThan(0);
    for (const file of domainFiles) {
      const source = readFileSync(file, 'utf8');
      for (const specifier of importSpecifiers(source)) {
        expect(specifier.startsWith('./'), `${file} imports outside domain: ${specifier}`).toBe(true);
      }
      for (const forbidden of [/\bwindow\b/, /\bdocument\b/, /\blocalStorage\b/, /\bMath\.random\b/, /\bDate\.now\b/]) {
        expect(source, `${file} matches ${forbidden}`).not.toMatch(forbidden);
      }
    }
  });

  it('keeps state modules below views and components', () => {
    for (const file of sourceFiles(join(SRC, 'state'))) {
      for (const specifier of importSpecifiers(readFileSync(file, 'utf8'))) {
        const allowed = specifier === 'react' || specifier.startsWith('../domain/') || specifier.startsWith('../fixtures/') || specifier.startsWith('./');
        expect(allowed, `${file} imports ${specifier}`).toBe(true);
      }
    }
  });

  it('keeps views behind the demo store rather than accessing persistence directly', () => {
    for (const file of sourceFiles(join(SRC, 'views'))) {
      for (const specifier of importSpecifiers(readFileSync(file, 'utf8'))) {
        expect(specifier, `${file} imports persistence directly`).not.toContain('state/persistence');
      }
    }
  });

  it('dispatches every route ID declared in routes.ts', () => {
    const routes = readFileSync(join(SRC, 'routes.ts'), 'utf8');
    const shell = readFileSync(join(SRC, 'app/AppShell.tsx'), 'utf8');
    const routeIds = [...new Set([...routes.matchAll(/\bid:\s*'([A-Z]\d+)'/g)].map((match) => match[1]!))].sort();
    const dispatchedIds = [...new Set([...shell.matchAll(/case\s+'([A-Z]\d+)':/g)].map((match) => match[1]!))].sort();
    expect(routeIds.length).toBeGreaterThan(0);
    expect(dispatchedIds).toEqual(routeIds);
  });
});

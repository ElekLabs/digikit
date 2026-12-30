// The import closure of the device tests, for their cache keys: every import is followed, a barrel's too, because Vitest loads every
// module a barrel re-exports whichever names the importer uses.
// Device suites share the regression aliases/TypeScript options. Follow their local source imports
// instead of making every runtime helper an input of every device task. Package/toolchain inputs
// remain declared by the caller; node_modules are deliberately outside this source closure.
import { existsSync, readFileSync } from 'node:fs';
import { createRequire, isBuiltin } from 'node:module';
import { dirname, isAbsolute, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

// TypeScript is a dependency of tests/regression in the real checkout; a workspaceRoot that is a fixture has no node_modules.
const regressionRequire = createRequire(fileURLToPath(new URL('../../tests/regression/package.json', import.meta.url)));

const CODE = /\.[cm]?[jt]sx?$/;

export const testImportInputs = (workspaceRoot) => {
  const config = join(workspaceRoot, 'tests/regression/tsconfig.json');
  const ts = regressionRequire('typescript');
  const parsed = ts.getParsedCommandLineOfConfigFile(
    config,
    {},
    {
      ...ts.sys,
      onUnRecoverableConfigFileDiagnostic: (diagnostic) => {
        throw new Error(ts.flattenDiagnosticMessageText(diagnostic.messageText, '\n'));
      },
    },
  );
  const errors = parsed.errors.filter((diagnostic) => diagnostic.code !== 18003); // Empty fixture projects are valid.
  if (errors.length)
    throw new Error(ts.formatDiagnosticsWithColorAndContext(errors, ts.createCompilerHost(parsed.options)));
  const options = parsed.options;
  const cache = new Map();
  // Without it TypeScript probes the disk again for every import of the same package or folder. It lives as long as this instance.
  const resolutions = ts.createModuleResolutionCache(workspaceRoot, (name) => name, options);
  // Each file is read once per instance (one createNodes call).
  const texts = new Map();
  const text = (file) => {
    if (!texts.has(file)) texts.set(file, readFileSync(file, 'utf8'));
    return texts.get(file);
  };
  const local = (file) => {
    const path = relative(workspaceRoot, file);
    return !isAbsolute(path) && !path.startsWith('../') && !path.split('/').includes('node_modules');
  };
  const imports = (file) => {
    if (cache.has(file)) return cache.get(file);
    // Keep an explicit missing .ts import in the inputs: a deleted helper must still select its consumers.
    const result = [];
    cache.set(file, result);
    if (!existsSync(file) || !CODE.test(file)) return result;
    const source = text(file);
    const syntax = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true);
    const check = (node) => {
      if (
        ts.isCallExpression(node) &&
        (node.expression.kind === ts.SyntaxKind.ImportKeyword ||
          (ts.isIdentifier(node.expression) && node.expression.text === 'require')) &&
        (node.arguments.length !== 1 || !ts.isStringLiteralLike(node.arguments[0])) &&
        // `import(/* @vite-ignore */ url)`: Vite does not load it either, the test reads a declared artifact
        !(
          node.arguments.length === 1 &&
          /@vite-ignore/.test(source.slice(node.arguments[0].getFullStart(), node.arguments[0].getStart()))
        )
      )
        throw new Error(`Computed test import needs explicit input review: ${file}`);
      ts.forEachChild(node, check);
    };
    check(syntax);
    for (const { fileName: imported } of ts.preProcessFile(source, true, true).importedFiles) {
      // A relative data file (`./x.css`, `./x.toml?raw`, a Vite query) is read by the bundler: a leaf of the closure.
      const query = imported.indexOf('?');
      const specifier = query < 0 ? imported : imported.slice(0, query);
      if (specifier.startsWith('.') && /\.[a-z0-9]+$/i.test(specifier) && !CODE.test(specifier)) {
        result.push(resolve(dirname(file), specifier));
        continue;
      }
      const resolved = ts.resolveModuleName(specifier, file, options, ts.sys, resolutions).resolvedModule
        ?.resolvedFileName;
      if (resolved) {
        if (local(resolved)) {
          result.push(resolved);
          // a `.js` import of generated code resolves to its `.d.ts`; the module Vitest loads is the `.js` beside it
          const js = resolved.endsWith('.d.ts') ? `${resolved.slice(0, -5)}.js` : null;
          if (js && existsSync(js)) result.push(js);
        }
        continue;
      }
      // Module resolution cannot resolve deleted files. Explicit source imports still have an
      // unambiguous path, including the paths aliases shared with Vitest in regression/tsconfig.json.
      let missing;
      if (specifier.startsWith('.')) missing = resolve(dirname(file), specifier);
      else
        for (const [pattern, replacements] of Object.entries(options.paths ?? {})) {
          const star = pattern.indexOf('*');
          const prefix = star < 0 ? pattern : pattern.slice(0, star);
          const suffix = star < 0 ? '' : pattern.slice(star + 1);
          if (star < 0 ? specifier !== pattern : !specifier.startsWith(prefix) || !specifier.endsWith(suffix)) continue;
          if (replacements.length !== 1) throw new Error(`Ambiguous local test import: ${specifier} in ${file}`);
          const matched = star < 0 ? '' : specifier.slice(prefix.length, specifier.length - suffix.length);
          missing = resolve(options.baseUrl ?? dirname(config), replacements[0].replace('*', matched));
          break;
        }
      if (!missing && isBuiltin(specifier)) continue;
      if (!missing) throw new Error(`Cannot resolve test import: ${specifier} in ${file}`);
      if (!/\.[cm]?tsx?$/.test(missing) || !local(missing))
        throw new Error(`Cannot resolve local test import: ${specifier} in ${file}`);
      result.push(missing);
    }
    return result;
  };
  const closures = new Map();
  return (files) => {
    const key = files.join('\n');
    if (closures.has(key)) return [...closures.get(key)];
    const reached = new Set();
    const visit = (file) => {
      if (reached.has(file)) return;
      reached.add(file);
      imports(file).forEach(visit);
    };
    for (const file of files) visit(resolve(workspaceRoot, file));
    const sorted = [...reached].map((file) => `{workspaceRoot}/${relative(workspaceRoot, file)}`).toSorted();
    closures.set(key, sorted);
    return [...sorted];
  };
};

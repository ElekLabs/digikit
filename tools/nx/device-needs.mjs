// Reads the `export const needs = deviceNeeds({ ... })` block of a device test from the syntax tree (the harness runs the same block).
// The argument holds literals only: strings, `true`, arrays and plain objects (`as const` allowed). `variants` is a list of such objects. The value goes to `parseNeeds`, the one validator.
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { NEEDS_FIELDS, parseNeeds, selectingPart } from '../../packages/test-support/src/device-needs.ts';

const regressionRequire = createRequire(fileURLToPath(new URL('../../tests/regression/package.json', import.meta.url)));
const ts = regressionRequire('typescript');

// Cached by file text (the Nx daemon keeps this process alive; a changed file has another text).
const cache = new Map();

const kindOf = (node) => ts.SyntaxKind[node.kind] ?? 'expression';

const parsed = (file, text) => {
  const hit = cache.get(file);
  if (hit?.text === text) return hit.result;
  const result = read(file, text);
  cache.set(file, { text, result });
  return result;
};

/** Whether a test file declares needs: a top-level `needs = deviceNeeds(...)` statement, found in the syntax tree. */
export const hasNeeds = (file, text) => parsed(file, text) !== null;

/** The needs of a test file: `parseNeeds` of its `deviceNeeds` block. Throws, naming the file, when the file has none. */
export const readNeeds = (file, text) => {
  const result = parsed(file, text);
  if (result === null)
    throw new Error(
      `${file}: the needs block is missing: a device test declares \`export const needs = deviceNeeds({ ... })\``,
    );
  return result.spec;
};

/**
 * Whether an edit of a test file from `before` to `after` leaves everything that decides its device runs as it was: both versions have a needs
 * block, the rest of the file is the same text, and the blocks differ only in their descriptive fields (`DESCRIPTIVE_FIELDS`).
 */
export const needsEditSelectsNothing = (file, before, after) => {
  if (before === null || after === null || before === after) return false;
  if (!hasNeeds(file, before) || !hasNeeds(file, after)) return false;
  if (withoutNeeds(file, before) !== withoutNeeds(file, after)) return false;
  const [a, b] = [before, after].map((text) => JSON.stringify(selectingPart(readNeeds(file, text)), keysSorted));
  return a === b;
};
const keysSorted = (_, v) =>
  v && typeof v === 'object' && !Array.isArray(v)
    ? Object.fromEntries(
        Object.keys(v)
          .toSorted()
          .map((k) => [k, v[k]]),
      )
    : v;

/** The text of a test file without its needs statement: what the test itself says (the needs block would answer any question put to the file). */
export const withoutNeeds = (file, text) => {
  const result = parsed(file, text);
  if (result === null) return text;
  const [start, end] = result.range;
  return text.slice(0, start) + text.slice(end);
};

const read = (file, text) => {
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
  const at = (node) => `${file}:${source.getLineAndCharacterOfPosition(node.getStart(source)).line + 1}`;
  const isCall = (node) =>
    ts.isCallExpression(node) && ts.isIdentifier(node.expression) && node.expression.text === 'deviceNeeds';
  // Only the top-level `needs = deviceNeeds(...)` counts; any other call of deviceNeeds is not accepted.
  const blocks = [];
  for (const st of source.statements) {
    if (!ts.isVariableStatement(st)) continue;
    for (const d of st.declarationList.declarations)
      if (ts.isIdentifier(d.name) && d.name.text === 'needs' && d.initializer && isCall(d.initializer))
        blocks.push({ node: d.initializer, at: at(d), statement: st });
  }
  if (blocks.length === 0) return null;
  if (blocks.length > 1) throw new Error(`${blocks[1].at}: two deviceNeeds blocks`);
  const call = blocks[0].node;
  const arg = call.arguments[0];
  if (call.arguments.length !== 1 || !arg) throw new Error(`${at(call)}: deviceNeeds takes exactly one object`);

  const unwrap = (node) => {
    while (ts.isAsExpression(node) || ts.isParenthesizedExpression(node) || ts.isSatisfiesExpression(node))
      node = node.expression;
    return node;
  };
  const literal = (node, path) => {
    node = unwrap(node);
    if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return node.text;
    if (node.kind === ts.SyntaxKind.TrueKeyword) return true;
    if (ts.isArrayLiteralExpression(node)) return node.elements.map((e, i) => literal(e, `${path}[${i}]`));
    if (ts.isObjectLiteralExpression(node)) {
      const out = {};
      for (const prop of node.properties) {
        const name =
          ts.isPropertyAssignment(prop) && (ts.isIdentifier(prop.name) || ts.isStringLiteral(prop.name))
            ? prop.name.text
            : null;
        if (name === null || !ts.isPropertyAssignment(prop))
          throw new Error(`${at(prop)}: deviceNeeds.${path} must be a literal (found ${kindOf(prop)})`);
        out[name] = literal(prop.initializer, path === '' ? name : `${path}.${name}`);
      }
      return out;
    }
    throw new Error(`${at(node)}: deviceNeeds.${path} must be a literal (found ${kindOf(node)})`);
  };

  const top = unwrap(arg);
  if (!ts.isObjectLiteralExpression(top))
    throw new Error(`${at(arg)}: deviceNeeds.(argument) must be a literal (found ${kindOf(top)})`);
  for (const prop of top.properties) {
    const name =
      ts.isPropertyAssignment(prop) && (ts.isIdentifier(prop.name) || ts.isStringLiteral(prop.name))
        ? prop.name.text
        : null;
    if (name !== null && !NEEDS_FIELDS.includes(name)) throw new Error(`${at(prop)}: unknown field ${name}`);
  }
  const statement = blocks[0].statement;
  return { spec: parseNeeds(literal(top, ''), file), range: [statement.getFullStart(), statement.getEnd()] };
};

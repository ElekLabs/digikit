// Which exports the system package needs for itself, read from its own C: a caller inside the package is a user too (package-users.ts).
// Pure: the sources' texts are given (tools/nx/package-users.mjs reads them).

// comments and attributes hold names and parentheses that are no code of a function
const ignored = /\/\*[\s\S]*?\*\/|\/\/[^\n]*|__attribute__\s*\(\((?:[^()]|\([^()]*\))*\)\)/g;
// a definition starts at the left margin with its type; the name is the word before the parameter list
const definition =
  /^(?!typedef\b|#)[A-Za-z_][^;={}()\n]*?(?:\(\([^()]*(?:\([^()]*\))*\)\)[^;={}()\n]*?)?\b(\w+)\s*\([^;{]*\)\s*\{/gm;

/** The functions that C source text defines, static ones too: name to body, braces included. */
export function functionBodies(source: string): Map<string, string> {
  const text = source.replace(ignored, '');
  const out = new Map<string, string>();
  for (const match of text.matchAll(definition)) {
    const open = match.index + match[0].length - 1;
    let end = open + 1;
    for (let depth = 1; depth && end < text.length; end++) depth += text[end] === '{' ? 1 : text[end] === '}' ? -1 : 0;
    out.set(match[1]!, text.slice(open, end));
  }
  return out;
}

// a body of one call, its value returned or not
const oneCall = /^\{\s*(?:return\s+)?(\w+)\s*\([^;]*\)\s*;\s*\}$/;

/** The exports that the package needs whoever else calls them: the code of another export calls it (through any number of the
 *  package's own functions), or it is nothing but one call of another export, so linking it would save no code. */
export function neededInPackage(exports: readonly string[], functions: ReadonlyMap<string, string>): Set<string> {
  const served = new Set(exports);
  const out = new Set<string>();
  for (const name of served) {
    const body = functions.get(name);
    if (!body) continue;
    const thin = oneCall.exec(body)?.[1];
    if (thin && served.has(thin)) out.add(name);
    const seen = new Set([name]);
    const todo = [body];
    while (todo.length) {
      for (const [word] of todo.pop()!.matchAll(/\b\w+\b/g)) {
        if (seen.has(word)) continue;
        seen.add(word);
        if (served.has(word)) out.add(word);
        const next = functions.get(word);
        if (next) todo.push(next);
      }
    }
  }
  return out;
}

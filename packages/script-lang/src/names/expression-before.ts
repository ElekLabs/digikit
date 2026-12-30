/** The expression that ends at the `.` at `dot`, such as `ctx.random(phase)` or `lists[i]`. Empty when there is none. */
export function expressionBefore(code: string, dot: number): string {
  let at = dot;
  const skipBrackets = () => {
    let depth = 0;
    do {
      const c = code[--at];
      if (c === ')' || c === ']') depth++;
      else if (c === '(' || c === '[') depth--;
    } while (depth > 0 && at > 0);
  };
  for (;;) {
    while (code[at - 1] === ')' || code[at - 1] === ']') skipBrackets();
    while (/\w/.test(code[at - 1] ?? '')) at--;
    if (code[at - 1] !== '.') return code.slice(at, dot);
    at--;
  }
}

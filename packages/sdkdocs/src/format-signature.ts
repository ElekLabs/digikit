/** The longest signature kept on one line: about the width of the code block of the site. */
const WIDTH = 64;

/** A long signature with one parameter on each line: the last parenthesized group at the top level is its parameter list. */
export function formatSignature(signature: string): string {
  if (signature.length <= WIDTH) return signature;
  let depth = 0;
  let open = -1;
  let group: [number, number] | undefined;
  const commas: number[] = [];
  let found: number[] = [];
  for (let i = 0; i < signature.length; i++) {
    const c = signature[i];
    if (c === '(' && depth++ === 0) {
      open = i;
      commas.length = 0;
    } else if (c === ')' && --depth === 0) {
      group = [open, i];
      found = [...commas];
    } else if (c === ',' && depth === 1) commas.push(i);
  }
  if (!group) return signature;
  const [from, to] = group;
  const cuts = [from, ...found, to];
  const params = cuts.slice(1).map((end, i) => signature.slice((cuts[i] ?? 0) + 1, end).trim());
  return `${signature.slice(0, from + 1)}\n    ${params.join(',\n    ')}${signature.slice(to)}`;
}

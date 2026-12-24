/** The longest signature kept on one line: about the width of the code block of the site. */
const WIDTH = 64;

/** A signature cut at its parameter list, each part the source text of a node of the parse tree. */
export interface SignatureParts {
  /** Up to the parameter list. */
  head: string;
  params: string[];
  /** After the parameter list. */
  tail: string;
}

/** The signature for a code block: a long one with one parameter on each line. */
export function formatSignature(signature: string, parts: SignatureParts | undefined): string {
  if (signature.length <= WIDTH || !parts || parts.params.length === 0) return signature;
  return `${parts.head}(\n    ${parts.params.join(',\n    ')})${parts.tail}`;
}

import type { Node } from 'web-tree-sitter';
import type { Callable, Param } from './callable.ts';
import type { SignatureParts } from './format-signature.ts';

const nameTypes = new Set(['identifier', 'field_identifier', 'type_identifier', 'primitive_type']);

/** The identifier a declarator declares, looking through pointers, arrays, parentheses and function parameter lists. */
export function declaredName(declarator: Node | null): Node | undefined {
  let node: Node | null = declarator;
  while (node) {
    if (nameTypes.has(node.type)) return node;
    node = node.childForFieldName('declarator') ?? node.namedChildren.find((c) => c.type !== 'comment') ?? null;
  }
  return undefined;
}

/** The function_declarator that carries the parameter list, looking through pointer (return type) and parenthesised wrappers. */
export function functionDeclarator(declarator: Node | null): Node | undefined {
  let node: Node | null = declarator;
  while (node) {
    if (node.type === 'function_declarator') return node;
    if (
      node.type !== 'pointer_declarator' &&
      node.type !== 'parenthesized_declarator' &&
      node.type !== 'array_declarator'
    )
      return undefined;
    node = node.childForFieldName('declarator') ?? node.namedChildren[0] ?? null;
  }
  return undefined;
}

function countPointers(declarator: Node | null, stop: Node): number {
  let n = 0;
  let node: Node | null = declarator;
  while (node && node.id !== stop.id) {
    if (node.type === 'pointer_declarator') n++;
    node = node.childForFieldName('declarator') ?? node.namedChildren[0] ?? null;
  }
  return n;
}

const squash = (s: string) => s.replace(/\s+/g, ' ').trim();

function paramOf(node: Node): Param | undefined {
  if (node.type === 'variadic_parameter') return { name: undefined, type: '...' };
  if (node.type !== 'parameter_declaration') return undefined;
  const name = declaredName(node.childForFieldName('declarator'));
  const text = name
    ? node.text.slice(0, name.startIndex - node.startIndex) + node.text.slice(name.endIndex - node.startIndex)
    : node.text;
  return { name: name?.text, type: squash(text) };
}

/**
 * The call shape behind a declarator whose declarator chain holds a parameter list, or undefined when there is none.
 * `typeNode` is the declaration's type specifier: its text is the return type, with one ` *` per pointer on the declared function's return.
 */
export function callableOf(typeNode: Node | null, declarator: Node | null): Callable | undefined {
  const fd = functionDeclarator(declarator);
  if (!fd || !declarator) return undefined;
  const isPointerToFunction = fd.childForFieldName('declarator')?.type === 'parenthesized_declarator';
  const stars = isPointerToFunction ? 0 : countPointers(declarator, fd);
  const params = (fd.childForFieldName('parameters')?.namedChildren ?? [])
    .map(paramOf)
    .filter((p): p is Param => p !== undefined);
  const [only] = params;
  const list =
    params.length === 1 && only !== undefined && only.name === undefined && only.type === 'void' ? [] : params;
  return { returnType: squash(`${typeNode?.text ?? 'int'}${' *'.repeat(stars)}`), params: list };
}

/** The parts of the declaration `node`, up to the offset `end` of its text, around the parameter list of `declarator`; none without a list. */
export function signatureParts(node: Node, declarator: Node | null, end: number): SignatureParts | undefined {
  const list = functionDeclarator(declarator)?.childForFieldName('parameters');
  if (!list) return undefined;
  const part = (from: number, to: number) => squash(node.text.slice(from, to));
  return {
    head: part(0, list.startIndex - node.startIndex),
    params: list.namedChildren.filter((c) => c.type !== 'comment').map((c) => squash(c.text)),
    tail: part(list.endIndex - node.startIndex, end).replace(/;$/, ''),
  };
}

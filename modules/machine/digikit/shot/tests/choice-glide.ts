// The comparison of a stock track's words in two boots, with and without the machines service (choice-words.device.test.ts). Plain logic: choice-glide.test.ts.

/** Reads a block of a glide by a control change: the block of its first step is told apart from the block before to a hundredth of a block. */
export const FINE_GLIDE = 100;
/** The blocks of a glide by a control change that two boots compare. */
export const GLIDE = 290;
/** Values that one boot's reads of an LFO may miss: the interrupt that a busy firmware runs late is followed by the next one closer than two reads. */
const MISSED = 2;

/** One word's values for each word of a row, and how many blocks late the first step after the control change came (0: the first block that it can). */
export interface Glide {
  words: number[][];
  late: number;
}

/**
 * A glide by a control change from its reads, `perBlock` a block: each row is the words, then the raw word that the control change writes. `word` is the column that it
 * moves. Each word is given once a block, from the block of its first step after the control change. Every value is read at the same place in a block: some words
 * are written twice a block, so a read at another place (the one before the control change) shows another value.
 */
export function blockGlide(rows: number[][], word: number, perBlock = FINE_GLIDE, blocks = GLIDE): Glide & { taken: number; first: number } {
  const taken = rows.findIndex((r) => r.at(-1) !== rows[0]!.at(-1));
  const first = rows.findIndex((r) => r[word] !== rows[0]![word]);
  if (taken <= 0 || first < taken) throw new Error(`no glide from the control change: taken at read ${taken}, first step at read ${first}`);
  if (first + perBlock * blocks > rows.length) throw new Error(`${rows.length} reads do not hold ${blocks} blocks from read ${first}`);
  // half a block after each step, clear of the interrupt's writes
  const words = rows[0]!.slice(0, -1).map((_, i) => Array.from({ length: blocks }, (__, b) => rows[first + perBlock * b + Math.floor(perBlock / 2)]![i]!));
  // the smoother steps once a block, so its first step is at most a block after the raw word
  return { words, late: Math.max(0, Math.ceil((first - taken) / perBlock) - 1), taken, first };
}

/** Does the word take two values at most in both boots? The frame builder writes such a word to and fro, and where the reads began says which one is first. */
const toAndFro = (a: number[], b: number[]) => new Set(a).size <= 2 && new Set(b).size <= 2;

/**
 * Do two boots show one word take the same values in the same order? All but `MISSED` values of each list are in the other, in order. A word that goes to and fro
 * is judged by its values.
 */
export function sameValues(a: number[], b: number[]): boolean {
  if (toAndFro(a, b)) return [...new Set(a)].toSorted().join() === [...new Set(b)].toSorted().join();
  const inOrder = Array.from({ length: a.length + 1 }, () => Array.from({ length: b.length + 1 }, () => 0));
  for (let i = 1; i <= a.length; i++)
    for (let j = 1; j <= b.length; j++) inOrder[i]![j] = a[i - 1] === b[j - 1] ? inOrder[i - 1]![j - 1]! + 1 : Math.max(inOrder[i - 1]![j]!, inOrder[i]![j - 1]!);
  return Math.max(a.length, b.length) - inOrder[a.length]![b.length]! <= MISSED;
}

/** Do two boots show one word the same in every block? A word that goes to and fro is judged by its values. */
function sameBlocks(a: number[], b: number[]): boolean {
  if (toAndFro(a, b)) return sameValues(a, b);
  return a.length === b.length && a.every((v, n) => v === b[n]);
}

function wordDifferences(without: number[][], got: number[][], same: (a: number[], b: number[]) => boolean): string[] {
  return without.flatMap((values, i) => {
    const other = got[i] ?? [];
    if (same(values, other)) return [];
    const at = Math.max(0, values.findIndex((v, n) => v !== other[n]));
    return [`word ${i} from ${at}: without ${values.slice(at, at + 12).join(' ')} with ${other.slice(at, at + 12).join(' ')}`];
  });
}

/** What differs between two glides by a control change: every word in every block, and the block of the first step. */
export function glideDifferences(without: Glide, got: Glide): string[] {
  const start = without.late === 0 && got.late === 0 ? [] : [`first step: ${without.late} blocks late without, ${got.late} with`];
  return [...start, ...wordDifferences(without.words, got.words, sameBlocks)];
}

/** What differs between two boots' words where only the values that each word takes in turn can be compared (the knob, the LFO). */
export const valueDifferences = (without: number[][], got: number[][]) => wordDifferences(without, got, sameValues);

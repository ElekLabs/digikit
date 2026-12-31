/** The descriptor of a filter (`dk_filter_desc`), read from the words of its data by the generated contract. */
import { DK_FILTER_MAGIC, DK_FILTER_V1, FILTER_DESC_FIELDS } from './gen_filter_contract.ts';
import { ConformError } from './spec.ts';

export type FilterDesc = Record<(typeof FILTER_DESC_FIELDS)[number], number>;

/** The number of words to read. */
export const FILTER_DESC_WORDS = FILTER_DESC_FIELDS.length;

/** `words` at `symbol` as a descriptor; refused when it is none or follows another version of the contract. */
export function filterDescOf(symbol: string, words: readonly number[] | undefined): FilterDesc {
  const desc = Object.fromEntries(FILTER_DESC_FIELDS.map((f, i) => [f, words?.[i] ?? 0])) as FilterDesc;
  if (desc.magic !== DK_FILTER_MAGIC) throw new ConformError(`${symbol} is no dk_filter_desc`);
  if (desc.contract !== DK_FILTER_V1)
    throw new ConformError(
      `${symbol} follows version ${desc.contract} of the filter contract; this rig knows version ${DK_FILTER_V1}. Build the filter against the current sdk/dsp/contract/dk_filter.inc.`,
    );
  return desc;
}

/** The load results of the provider files (services) as text: which of them failed, and why. */
import { LOAD_STATUS } from './gen_proto.ts';
import { asciiOf, declDiagnosis } from './runtime-log.ts';

const E_MISSING = -73;

/**
 * One provider MOD_LOAD event as text: `provider fx.d res -7 E_IMPORT`; the name is the first four characters of the file name. An E_DECL_KIND refusal names the first
 * item that `init` and the header table do not both hold: the event's service hash word is the item's first word and its base word the tag, plus 0x100 when only
 * the header table has the item (loader/mod.rs `decl_diff`): `provider mach res -79 E_DECL_KIND (EXPORTS 946ae751 not declared)`.
 */
export function providerFailureLine(args: readonly number[]): string {
  const res = args[1]! | 0;
  let line = `provider ${asciiOf(args[2]!)} res ${res} ${LOAD_STATUS.find(([code]) => code === res)?.[1] ?? '?'}`;
  const why = declDiagnosis(args);
  return why ? `${line} (${why})` : line;
}

/**
 * The failed provider lines without the dependents: the boot also logs a provider that was refused only because a service it needs was refused (E_MISSING, and its service
 * hash word is the hash of that need). That line repeats the cause, so it is dropped when a provider of that hash failed with a cause of its own (a result other than
 * E_MISSING); an E_MISSING line whose need is not such a provider is itself the best answer and stays.
 */
export function rootProviderFailures<T extends { args: readonly number[] }>(failed: readonly T[]): T[] {
  const withCause = new Set(failed.filter((e) => (e.args[1]! | 0) !== E_MISSING).map((e) => e.args[3]));
  return failed.filter((e) => (e.args[1]! | 0) !== E_MISSING || !withCause.has(e.args[3]));
}

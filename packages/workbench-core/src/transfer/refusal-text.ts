// What a refused live load says, from the runtime's refusal detail word (dk-session `refusalDetail`: rule << 24 | package << 16 | arg16).
// The words name the service, file or pool the rule is about; a name the workbench cannot resolve from its 16-bit hash is told by the hash.
import { refusalDetail, nameHash, type PoolEntry } from '@digi/dk-session';
import { POOLS, type PoolInfo } from '../gen_resources.ts';
import { holdersText, type Held } from '../modules/holders.ts';

/** The core's record in a refusal word: a pool owned by the runtime itself. */
const CORE_PACKAGE = 0xff;

/** The names a refusal's 16-bit hashes resolve against: the service stems and file names the workbench knows. */
export interface RefusalNames {
  services: readonly string[];
  /** What the loaded modules claim (`loadedClaims`) and the device's counts, for the sentence of a full pool; absent when they are not known. */
  held?: readonly Held[];
  capacity?: readonly PoolEntry[] | null;
}

/** The package byte of a pool that no service declares (the runtime's `pool_detail`): there is no record to name. */
const NO_SERVICE_PACKAGE = 0xfe;

/** `E_MISSING` (-73) in the 16 bits a refusal word keeps. */
const E_MISSING_LOW16 = 0xffb7;

const hex = (n: number) => n.toString(16).padStart(4, '0');

function serviceNamed(arg: number, names: RefusalNames): string {
  const found = names.services.filter((s) => (nameHash(s) & 0xffff) === arg);
  return found.length === 1 ? found[0]! : `a service (hash ${hex(arg)})`;
}

/** The pool a refusal's argument names: the catalogue pools whose name hash ends in `arg` (the owner is a record index the workbench cannot read, 0xff is the core). */
function poolNamed(pkg: number, arg: number): PoolInfo | undefined {
  const same = POOLS.filter((p) => (p.hash & 0xffff) === arg);
  const owned = same.filter((p) => (p.id.startsWith('core.') ? pkg === CORE_PACKAGE : pkg !== CORE_PACKAGE));
  const pick = owned.length ? owned : same;
  return pick.length === 1 ? pick[0] : undefined;
}

const stemOf = (path: string) => (path.split('/').pop() ?? path).replace(/\.\w+$/, '');

/**
 * The exact reason for a refused live change, or none when the word carries no detail (the runtime sent none, or the debug module that logs it is not loaded).
 * `module` is the file that was loaded: a rule that is about "the package" without naming it is about this file.
 */
export function refusalReason(word: number | undefined, module: string, names: RefusalNames): string | undefined {
  const d = word === undefined ? null : refusalDetail(word);
  if (!d) return undefined;
  const me = stemOf(module);
  switch (d.rule) {
    case 'need not met': {
      const svc = serviceNamed(d.arg, names);
      return `${me} needs ${svc}: it is not loaded, and no file on the card provides it.`;
    }
    case 'need at another version':
      return `${me} needs ${serviceNamed(d.arg, names)} at another major version than the one on the card.`;
    case 'need cycle':
      return `${me} and a service it needs need each other.`;
    case 'provider not startable':
      return `${serviceNamed(d.arg, names)} is on the card but the boot refused it, so ${me} cannot use it. Replace the file.`;
    case 'pool short': {
      const pool = poolNamed(d.package, d.arg);
      if (!pool) return `Not enough room for ${me}: a pool (hash ${hex(d.arg)}) is short.`;
      const what = pool.title ?? pool.label;
      const label = what ? ` (${what})` : '';
      if (d.package === NO_SERVICE_PACKAGE) return `${me} uses ${pool.id}${label}, which no service it needs offers.`;
      const holders = names.held && holdersText(names.held, pool.ownerHash, pool.hash, names.capacity ?? null);
      const full = holders ? `${what ?? pool.id} is full: ${holders}.` : `${pool.id}${label} is short.`;
      return `Not enough ${pool.unit} for ${me}: ${full} Unload a module that uses it.`;
    }
    case 'store busy':
      return 'The card is busy. Try again.';
    case 'admission refused':
      return `The runtime's rules refuse ${me} (status ${d.arg}): another module owns what it takes, or a key or a limit does not allow it.`;
    case 'file refused':
      return `The file of ${me} did not pass its checks (status ${d.arg}).`;
    case 'needed service refused':
      return `A service ${me} needs was refused when it was tried (record ${d.package}).`;
    case 'refused':
      // a service whose start failed with E_MISSING (-73, low 16 bits): the project service does so when the firmware's current project cannot be read; the word names no service
      return d.arg === E_MISSING_LOW16
        ? `A service ${me} needs could not start: the project service cannot read the project the firmware has current. Restart the device to load it at the boot.`
        : `Refused (${d.rule}, status ${d.arg}).`;
    case 'dsp entries have no owner':
      return `The DSP part of ${me} needs a service that owns voices or effects, and none is up or on the card.`;
    default:
      return `Refused (${d.rule}, status ${d.arg}).`;
  }
}

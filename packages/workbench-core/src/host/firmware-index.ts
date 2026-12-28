// What the Firmware page's Explore tab asks of the firmware databases, as the desktop's FirmwareIndex answers
// (apps/desktop/src-tauri/src/symbols/index.rs). Everything comes from local files; the site has none of it.

export type FirmwareCpu = 'sharc' | 'coldfire';

export type FirmwareDatabaseState =
  'ready' | 'missing' | 'unreadable' | 'no_views' | 'other_version' | 'stale' | 'wrong_release';

export interface FirmwareDatabase {
  cpu: FirmwareCpu;
  path: string;
  state: FirmwareDatabaseState;
  /** Why it is not ready. */
  message: string | null;
  /** The command, run from the repository root, that makes it ready. */
  command: string | null;
  buildDate: string | null;
}

export interface FirmwareFunctionRef {
  cpu: FirmwareCpu;
  entry: number;
  name: string | null;
  nameSource: string | null;
}

export interface FirmwareParameterRef {
  id: string;
  page: string;
  name: string;
  /** `track` or `master`. */
  scope: string;
}

export interface FirmwareQuery {
  text: string;
  /** Both processors when there is none. */
  cpu?: FirmwareCpu;
  namedOnly: boolean;
  /** The most results of each group. */
  limit: number;
}

export interface FirmwareHit extends FirmwareFunctionRef {
  /** The string of the function that was found, when it was not the function itself. */
  string: string | null;
}

export interface FirmwareHits {
  hits: FirmwareHit[];
  more: boolean;
}

export interface FirmwareResults {
  parameters: FirmwareParameterRef[];
  dsp: FirmwareHits;
  main: FirmwareHits;
  databases: FirmwareDatabase[];
}

export interface FirmwareLinks {
  functions: (FirmwareFunctionRef & { sites: number })[];
  /** The functions the list leaves out. */
  more: number;
}

export interface FirmwareFunction extends FirmwareFunctionRef {
  nameMark: string | null;
  role: string | null;
  text: string | null;
  insns: number | null;
  /** The instructions of one call in its own code, as estimated without running it. */
  cost: number | null;
  costNote: string | null;
  /** The nearest function that reads a parameter, and the calls from it down to this one. */
  path: { parameter: FirmwareParameterRef; others: number; functions: FirmwareFunctionRef[] } | null;
  reads: (FirmwareParameterRef & { how: string })[];
  readsNote: string | null;
  callers: FirmwareLinks;
  callersOutside: number;
  callees: FirmwareLinks;
  /** Calls and jumps to addresses that lie in no known function. */
  outside: { address: number; jump: boolean }[];
  unknownCalls: number;
  unknownJumps: number;
  callsNote: string | null;
  pair: { release: string; entry: number } | null;
  pairNote: string | null;
  evidence: { kind: string; text: string; ref: string }[];
}

export interface FirmwareParameter extends FirmwareParameterRef {
  short: string | null;
  alias: string | null;
  readers: FirmwareFunctionRef[];
  readersNote: string | null;
}

/** The questions about one release; `Release` says which databases. */
export interface FirmwareIndexCalls<Release> {
  databases(release: Release): Promise<FirmwareDatabase[]>;
  search(release: Release, query: FirmwareQuery): Promise<FirmwareResults>;
  /** Null when the database has no function at `entry`. */
  function(release: Release, cpu: FirmwareCpu, entry: number): Promise<FirmwareFunction | null>;
  parameter(release: Release, id: string): Promise<FirmwareParameter | null>;
}

/** By the release's stock hash: the host picks the files. */
export interface FirmwareExploreHost extends FirmwareIndexCalls<string> {
  releases(): Promise<{ device: string; firmware: string; sha256: string }[]>;
}

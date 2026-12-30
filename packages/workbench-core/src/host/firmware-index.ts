// What the Explore page asks of the firmware databases, as the desktop's FirmwareIndex answers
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
  /** How the name reads where that is shorter; the index decides. */
  shortName?: string;
  /** What the code looks like; only where there is no name. */
  label: string | null;
  nameSource: string | null;
  mark: 'sure' | 'guess' | null;
  /** The release of the image that the name was taken from. */
  carriedFrom: { device: string; firmware: string } | null;
}

export interface FirmwareParameterRef {
  id: string;
  page: string;
  name: string;
  /** `track` or `master`. */
  scope: string;
}

export interface FirmwareQuery {
  /** Narrows nothing when it is empty. */
  text: string;
  /** Both processors when there is none. */
  cpu?: FirmwareCpu;
  namedOnly: boolean;
  /** The number of rows of the list before the page. */
  offset: number;
  limit: number;
}

export type FirmwareSectionId = 'parameters' | 'dsp' | 'main';

/** One part of the list, with the number of its rows on all pages together. */
export interface FirmwareSection {
  id: FirmwareSectionId;
  count: number;
}

export type FirmwareRow =
  | (FirmwareParameterRef & { kind: 'parameter' })
  | (FirmwareFunctionRef & {
      kind: 'function';
      /** The string of the function that was found, when it was not the function itself. */
      string: string | null;
    });

/** One page of the list of a release: its parameters, then the DSP's functions and the main processor's. */
export interface FirmwarePage {
  /** Changes when a database was written or replaced: rows of another revision do not fit. */
  revision: string;
  /** In the order of the list, also the empty ones. */
  sections: FirmwareSection[];
  offset: number;
  rows: FirmwareRow[];
  /** The parameter that the text names, when it names exactly one. */
  via: string | null;
  databases: FirmwareDatabase[];
}

/** An address of a release's code, in the processor's own unit: bytes on ColdFire, short words on SHARC. */
export interface FirmwareAddress {
  cpu: FirmwareCpu;
  address: number;
  /** A return address: the function of the call before it is meant. */
  ret: boolean;
}

/** The function that holds an address, and how far into it the address is. */
export interface FirmwareLocated extends FirmwareFunctionRef {
  offset: number;
}

/** `unknown`: no function of the database holds the address. `no-database`: the processor has none that is ready. */
export type FirmwareLocation = ({ state: 'found' } & FirmwareLocated) | { state: 'unknown' } | { state: 'no-database' };

export interface FirmwareLinks {
  functions: (FirmwareFunctionRef & { sites: number })[];
  /** The functions the list leaves out. */
  more: number;
}

/** Observed, not a load: `derives` wrote only values that then hold still, `signal` values that keep changing. */
export type FirmwareHow = 'derives' | 'signal';

export interface FirmwareResponse extends FirmwareParameterRef {
  how: FirmwareHow;
  /** When it first differed; null when not measured. */
  firstMs: number | null;
}

export interface FirmwareResponder extends FirmwareFunctionRef {
  firstMs: number | null;
}

/** How a parameter reaches the sound, as far as facts go. */
export interface FirmwarePath {
  parameter: FirmwareParameterRef;
  /** The function that loads it, then those seen to work state out from it, in order of time. */
  steps: (FirmwareResponder & { role: 'reads' | FirmwareHow })[];
  /** Functions that derive state from it and are not drawn. */
  more: number;
  /** A function was seen to change the signal with it. */
  sound: boolean;
  /** The number of cases that the observed parts rest on; 0 when nothing here was observed. */
  tests: number;
}

export interface FirmwareFunction extends FirmwareFunctionRef {
  role: string | null;
  text: string | null;
  insns: number | null;
  /**
   * The instructions of one call in its own code, as estimated without running it, or why they are not
   * known. Null where this processor's code has no estimate at all.
   */
  cost: { insns: number | null; note: string | null } | null;
  path: FirmwarePath | null;
  /** Null where no load of this processor is ever recorded. */
  reads: (FirmwareParameterRef & { how: string })[] | null;
  readsNote: string | null;
  /** What it was seen to respond to: the parameters it works state out from first. */
  /** Null where no run records a function of this processor. */
  responds: FirmwareResponse[] | null;
  respondsNote: string | null;
  callers: FirmwareLinks;
  callersOutside: number;
  callees: FirmwareLinks;
  /** Calls and jumps to addresses that lie in no known function. */
  outside: { address: number; jump: boolean }[];
  unknownCalls: number;
  unknownJumps: number;
  callsNote: string | null;
  /** The matching function of the paired release; `sha256` when a port describes that release. */
  pair: { device: string; sha256: string | null; entry: number } | null;
  pairNote: string | null;
  evidence: { kind: string; text: string; ref: string }[];
}

export interface FirmwareParameter extends FirmwareParameterRef {
  short: string | null;
  alias: string | null;
  readers: FirmwareFunctionRef[];
  readersNote: string | null;
  /** Seen to work state out from it, the earliest first. */
  derives: FirmwareResponder[];
  /** Seen to change the signal with it. */
  signal: FirmwareResponder[];
  /** Why nothing could be looked at, when both lists are empty for that reason. */
  respondsNote: string | null;
  path: FirmwarePath | null;
}

export interface FirmwareMapFunction {
  entry: number;
  /** In bytes. */
  size: number;
  name: string | null;
  shortName?: string;
  label: string | null;
  mark: 'sure' | 'guess' | null;
}

/** Functions that belong together, as indexes into the map's functions. */
export interface FirmwareBlock {
  name: string;
  functions: number[];
}

/** The code of one processor: every function once, in one block. */
export interface FirmwareCodeMap {
  cpu: FirmwareCpu;
  functions: FirmwareMapFunction[];
  blocks: FirmwareBlock[];
  /** Caller and callee, as indexes into the functions; each pair once. */
  calls: [number, number][];
  /** The parameters that a recorded run saw a function of this processor respond to. */
  measured: FirmwareParameterRef[];
}

/** The entries of the functions that a text finds, all of them. */
export type FirmwareMatches = Record<FirmwareCpu, number[]>;

/** The questions about one release; `Release` says which databases. */
export interface FirmwareIndexCalls<Release> {
  databases(release: Release): Promise<FirmwareDatabase[]>;
  list(release: Release, query: FirmwareQuery): Promise<FirmwarePage>;
  /** Null when the database has no function at `entry`. `via` is the parameter the person came from. */
  function(release: Release, cpu: FirmwareCpu, entry: number, via?: string): Promise<FirmwareFunction | null>;
  parameter(release: Release, id: string): Promise<FirmwareParameter | null>;
  codeMap(release: Release, cpu: FirmwareCpu): Promise<FirmwareCodeMap>;
  /** The same text finds the same functions as `list` does; empty when nothing is typed. */
  matches(release: Release, text: string): Promise<FirmwareMatches>;
  /** One answer for each address, in their order. */
  locate(release: Release, addresses: FirmwareAddress[]): Promise<FirmwareLocation[]>;
}

/** By the release's stock hash: the host picks the files. */
export interface FirmwareExploreHost extends FirmwareIndexCalls<string> {
  releases(): Promise<{ device: string; firmware: string; sha256: string }[]>;
}

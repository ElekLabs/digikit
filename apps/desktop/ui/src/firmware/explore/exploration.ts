// What is searched and open on the Explore tab, and the answers about it. It lives as long as the Firmware page, so
// another tab or page does not lose it.
import { createMemo, createResource, createSignal } from 'solid-js';
import type {
  FirmwareCpu,
  FirmwareDatabase,
  FirmwareExploreHost,
  FirmwareFunction,
  FirmwareQuery,
} from '@digi/workbench-core/host/firmware-index.ts';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import { chosenRelease } from './chosen-release';
import { LatestAnswer } from './latest-answer';
import { ResultPages } from './result-pages';
import { shownPage, shownResults } from './shown-answer';

/** `via` is the parameter the person came from, whose path the function page draws. */
export type ExploreItem =
  { kind: 'function'; cpu: FirmwareCpu; entry: number; via?: string } | { kind: 'parameter'; id: string };

/** One question's list on screen. */
export interface ResultView {
  pages: ResultPages;
  /** Counts the pages that came; read it to see new rows. */
  loads(): number;
  load(from: number, to: number): void;
  /** Why the latest rows asked for did not come. */
  failure(): unknown;
  /** Asks again for the rows that did not come. */
  retry(): void;
  /** Where the list was left. */
  place: { scrollTop: number; cursor: number };
}

export interface ExploreDeps {
  host?: FirmwareExploreHost;
  source?: TargetBinding;
  imageRevision?: unknown;
  imageFor(source: TargetBinding): Promise<string | undefined>;
}

export type Exploration = ReturnType<typeof createExploration>;

export function createExploration(deps: ExploreDeps) {
  const [visited, setVisited] = createSignal(false);
  const [chosen, setChosen] = createSignal<string>();
  const [text, setText] = createSignal('');
  const [cpu, setCpu] = createSignal<FirmwareCpu>();
  const [namedOnly, setNamedOnly] = createSignal(false);
  const [item, setItem] = createSignal<ExploreItem>();
  const [fromProfile, setFromProfile] = createSignal(false);
  const [checks, setChecks] = createSignal(0);

  const [releases] = createResource(
    () => visited() && deps.host,
    (from) => from.releases(),
  );
  const imageRequest = createMemo(() => {
    const source = deps.source;
    if (!visited() || chosen() || !source || source.target.kind === 'none') return;
    return { source, revision: deps.imageRevision };
  });
  const [image] = createResource(imageRequest, async (request) => ({
    hash: await deps.imageFor(request.source).catch(() => undefined),
  }));
  const release = createMemo(() =>
    chosenRelease(chosen(), settled(releases) ?? [], imageRequest() ? settled(image)?.hash : undefined),
  );

  // The databases' state comes with several answers; the one of the latest question stands.
  const [answered, setAnswered] = createSignal<{ sha256: string; all: FirmwareDatabase[] }>();
  const databaseAnswers = new LatestAnswer();
  async function askDatabases(from: FirmwareExploreHost, sha256: string) {
    const question = databaseAnswers.ask();
    const all = await from.databases(sha256);
    if (question.accept()) setAnswered({ sha256, all });
  }
  const databases = (): FirmwareDatabase[] => {
    const last = answered();
    return last && last.sha256 === release() ? last.all : [];
  };

  const [opened] = createResource(
    () => {
      const sha256 = release();
      const host = deps.host;
      return !!host && !!sha256 && { host, sha256, check: checks() };
    },
    async (request) => askDatabases(request.host, request.sha256),
  );

  /** What the field and the filters ask for now. */
  const wanted = createMemo(() => {
    const sha256 = release();
    const host = deps.host;
    if (!host || !sha256) return;
    const query = { text: text(), cpu: cpu(), namedOnly: namedOnly() };
    return { host, sha256, query, check: checks() };
  });
  /** The pages of one question, each asked of the host as its rows come into view. */
  async function listView(from: FirmwareExploreHost, sha256: string, query: Omit<FirmwareQuery, 'offset' | 'limit'>) {
    const [loads, setLoads] = createSignal(0);
    const pages = new ResultPages(
      async (offset, limit) => {
        const question = databaseAnswers.ask();
        const found = await from.list(sha256, { ...query, offset, limit });
        if (question.accept()) setAnswered({ sha256, all: found.databases });
        return found;
      },
      () => setLoads((count) => count + 1),
    );
    const view: ResultView = {
      pages,
      loads,
      // the pages keep what failed, so the rejection has nothing to add
      load: (first, end) => void pages.load(first, end).catch(() => {}),
      failure: () => (loads(), pages.failure()),
      retry: () => void pages.retry().catch(() => {}),
      place: { scrollTop: 0, cursor: 0 },
    };
    await pages.load(0, 1);
    return view;
  }
  const [answer] = createResource(wanted, async (request) => ({
    request,
    found: await listView(request.host, request.sha256, request.query),
  }));
  const results = () => shownResults(answer.error ? undefined : settled(answer), wanted());

  const [pageAnswer] = createResource(
    () => {
      const sha256 = release();
      const open = item();
      const host = deps.host;
      return !!host && !!sha256 && !!open && { host, sha256, open, check: checks() };
    },
    async ({ host: from, sha256, open }) => {
      try {
        if (open.kind === 'parameter') {
          const parameter = await from.parameter(sha256, open.id);
          return { sha256, open, parameter, function: null };
        }
        return { sha256, open, parameter: null, function: await from.function(sha256, open.cpu, open.entry, open.via) };
      } catch (error) {
        // a database that is gone or changed says so in its banner
        await askDatabases(from, sha256).catch(() => {});
        throw error;
      }
    },
  );

  /** Why the latest question has no answer. */
  const failure = (): unknown =>
    releases.error ?? opened.error ?? answer.error ?? results()?.found.failure() ?? pageAnswer.error;

  const page = () => shownPage(pageAnswer.error ? undefined : settled(pageAnswer), item(), release());

  const hotspot = new LatestAnswer();
  /**
   * Opens a hotspot of a profile; the page offers the way back until another request. `missing` when the database
   * does not have the function, and `superseded` when something else was asked in the meantime.
   */
  async function openHotspot(sha256: string, entry: number): Promise<'opened' | 'missing' | 'superseded'> {
    const question = hotspot.ask();
    // a hotspot with a function page is the DSP's
    const found = await deps.host?.function(sha256, 'sharc', entry).catch(() => null);
    if (!question.isLatest()) return 'superseded';
    if (!found) return 'missing';
    setChosen(sha256);
    setItem({ kind: 'function', cpu: 'sharc', entry });
    setFromProfile(true);
    return 'opened';
  }

  /** Opens the matching function of the other release; none when that release is not configured. */
  function pairLink(of: FirmwareFunction): (() => void) | undefined {
    const pair = of.pair;
    const other = (settled(releases) ?? []).find((entry) => entry.sha256 === pair?.sha256);
    if (!pair || !other) return;
    return () => {
      setChosen(other.sha256);
      setItem({ kind: 'function', cpu: of.cpu, entry: pair.entry });
    };
  }

  return {
    releases,
    release,
    databases,
    results,
    page,
    failure,
    text,
    cpu,
    namedOnly,
    item,
    fromProfile,
    setText,
    setCpu,
    setNamedOnly,
    /** The tab is on screen: from now on it asks the host. */
    visit: () => setVisited(true),
    /** Ask again, after a database was built. */
    check: () => setChecks((count) => count + 1),
    /** What is open stays of its release, even when the target is identified later. */
    open(next: ExploreItem) {
      setChosen(release());
      setItem(next);
    },
    /** Another release starts with nothing open. */
    chooseRelease(sha256: string) {
      if (sha256 === release()) return;
      setItem(undefined);
      setChosen(sha256);
    },
    openHotspot,
    pairLink,
    /** A hotspot that is still being asked about is no longer wanted. */
    dropHotspot: () => hotspot.drop(),
    /** The way back to the profile is gone, and so is a hotspot still being asked about. */
    leaveProfile() {
      hotspot.drop();
      setFromProfile(false);
    },
  };
}

// What is searched and open on the Explore page, and the answers about it. It lives as long as the app, so another
// page does not lose it.
import { createComputed, createMemo, createResource, createSignal, on } from 'solid-js';
import type {
  FirmwareCpu,
  FirmwareDatabase,
  FirmwareExploreHost,
  FirmwareFunction,
  FirmwareQuery,
  FirmwareRow,
} from '@digi/workbench-core/host/firmware-index.ts';
import { loadedEffects } from '@digi/workbench-core/calibration/effects.ts';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import type { LiveRun } from '@digi/workbench-core/live/live-run.ts';
import { chosenRelease } from './chosen-release';
import { LatestAnswer } from './latest-answer';
import { createRunning } from './live/running';
import { runningRows } from './live/running-rows';
import { createRunningView } from './live/running-view';
import { createPathExploration, type PathExplorationDeps } from './path/path-exploration';
import { createMapExploration } from './map/map-exploration';
import { ResultPages } from './result-pages';
import { shownPage, shownResults } from './shown-answer';

/** `via` is the parameter the person came from, whose path the function page draws. */
export type ExploreItem =
  | { kind: 'function'; cpu: FirmwareCpu; entry: number; via?: string }
  | { kind: 'parameter'; id: string }
  /** A box of the signal path, by its node id. */
  | { kind: 'stage'; id: string };

export type ExploreMode = 'list' | 'map' | 'path';

/** One question's list on screen. */
export interface ResultView {
  pages: Pick<ResultPages, 'head' | 'row'>;
  /** Counts the pages that came; read it to see new rows. */
  loads(): number;
  load(from: number, to: number): void;
  /** Why the latest rows asked for did not come. */
  failure(): unknown;
  /** Asks again for the rows that did not come. */
  retry(): void;
  /** The person is in the list, or left it: a list that changes by itself keeps its order meanwhile. */
  hold?(held: boolean): void;
  /** What a row costs, and that as a part of the dearest; nothing where no cost is measured. */
  cost?(row: FirmwareRow): { text: string; part: number } | undefined;
  /** Where the list was left. */
  place: { scrollTop: number; cursor: number };
}

export interface ExploreDeps extends Pick<PathExplorationDeps, 'captures' | 'stagesOf' | 'calibrationOf'> {
  host?: FirmwareExploreHost;
  source?: TargetBinding;
  imageRevision?: unknown;
  /** The app's live measurement; none where nothing can be measured. */
  liveRun?: LiveRun;
  /** Put the debug module on the target, which a measurement needs. */
  installDebug?(): void;
  /** A database was built or chosen. */
  databasesChanged?(): void;
  imageFor(source: TargetBinding): Promise<string | undefined>;
}

export type Exploration = ReturnType<typeof createExploration>;

export function createExploration(deps: ExploreDeps) {
  const [visited, setVisited] = createSignal(false);
  const [mode, setMode] = createSignal<ExploreMode>('list');
  const [chosen, setChosen] = createSignal<string>();
  const [text, setText] = createSignal('');
  const [cpu, setCpu] = createSignal<FirmwareCpu>();
  const [namedOnly, setNamedOnly] = createSignal(false);
  const [item, setItem] = createSignal<ExploreItem>();
  const [checks, setChecks] = createSignal(0);

  const [releases] = createResource(
    () => visited() && deps.host,
    (from) => from.releases(),
  );
  const imageRequest = createMemo(() => {
    const source = deps.source;
    if (!visited() || !source || source.target.kind === 'none') return;
    return { source, revision: deps.imageRevision };
  });
  const [image] = createResource(imageRequest, async (request) => ({
    source: request.source,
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
      // a box of the path needs no answer of the host
      return !!host && !!sha256 && !!open && open.kind !== 'stage' && { host, sha256, open, check: checks() };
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

  const open = (next: ExploreItem) => {
    setChosen(release());
    setItem(next);
  };
  const close = () => setItem(undefined);
  const map = createMapExploration({
    mode,
    host: () => deps.host,
    release,
    databases,
    checks,
    item,
    text,
    open,
    close,
  });

  const path = createPathExploration({
    release: () => (settled(releases) ?? []).find((entry) => entry.sha256 === release()),
    target: () => (deps.source?.target.kind === 'none' ? undefined : deps.source?.target),
    targetImage: () => {
      const last = imageRequest() ? settled(image) : undefined;
      return last && last.source === deps.source ? last.hash?.toLowerCase() : undefined;
    },
    get captures() {
      return deps.captures;
    },
    stagesOf: deps.stagesOf,
    calibrationOf: deps.calibrationOf,
    open: () => {
      const shown = item();
      return shown?.kind === 'stage' ? shown.id : undefined;
    },
    findFunction: async (name) => {
      const sha256 = release();
      if (!deps.host || !sha256) return;
      const query = { text: name, cpu: 'sharc' as const, namedOnly: false, offset: 0, limit: 10 };
      // a database marks a name that it took from a port with `~`
      const row = (await deps.host.list(sha256, query)).rows.find(
        (found) => found.kind === 'function' && found.name?.replace(/^~/, '') === name,
      );
      return row?.kind === 'function' ? { kind: 'function', cpu: row.cpu, entry: row.entry } : undefined;
    },
    effects: () => {
      const source = deps.source;
      void deps.imageRevision;
      if (mode() !== 'path' || !source || source.target.kind === 'none') return;
      return source.session().then(async (session) => loadedEffects(await session.modules()));
    },
  });

  // a selected step belongs to one picture, that of a release and a source, and ends with it
  const picture = createMemo(() => [mode(), release(), path.picture()].join(' '));
  createComputed(on(picture, () => setItem((shown) => (shown?.kind === 'stage' ? undefined : shown)), { defer: true }));

  const running = createRunning(
    deps.liveRun,
    release,
    () => {
      const shown = item();
      return shown?.kind === 'function' && shown.cpu === 'coldfire' ? shown.entry : undefined;
    },
    () => deps.installDebug?.(),
  );
  const filters = () => ({ text: text(), cpu: cpu(), namedOnly: namedOnly() });
  const ordered = createMemo(() => runningRows(running.recent(), filters(), running.shares()));
  const runningList = createRunningView({
    rows: ordered,
    filters,
    shares: running.shares,
    release: () => release() ?? '',
    databases,
  });

  return {
    mode,
    setMode,
    path,
    map,
    running,
    runningList,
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
    setText,
    setCpu,
    setNamedOnly,
    /** The page is on screen: from now on it asks the host. */
    visit: () => setVisited(true),
    /** Ask again, after a database was built. */
    check: () => {
      deps.databasesChanged?.();
      setChecks((count) => count + 1);
    },
    /** What is open stays of its release, even when the target is identified later. */
    open,
    close,
    /** Another release starts with nothing open. */
    chooseRelease(sha256: string) {
      if (sha256 === release()) return;
      setItem(undefined);
      setChosen(sha256);
    },
    pairLink,
    /** The page of a function of a release, from a link outside this tab. */
    openFunction(sha256: string, processor: FirmwareCpu, entry: number) {
      setChosen(sha256);
      setItem({ kind: 'function', cpu: processor, entry });
    },
  };
}

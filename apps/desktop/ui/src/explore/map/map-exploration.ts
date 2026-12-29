// What the map shows of the release that Explore looks at: how far into it, which parameter lights it and what
// the search leaves. The selection is Explore's own, shared with the list. It lives as long as the page does.
import { createComputed, createEffect, createMemo, createResource, createSignal, on, untrack } from 'solid-js';
import type { FirmwareCpu, FirmwareDatabase, FirmwareExploreHost } from '@digi/workbench-core/host/firmware-index.ts';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import { functionKey } from '@digi/workbench-core/function-id.ts';
import type { ExploreItem } from '../exploration';
import { codeAtlas } from './code-atlas';
import { runHighlight } from './highlight';
import { WHOLE_MAP, focusOnFunction, goInto, goOut, withinAtlas, type MapFocus, type MapTarget } from './map-focus';

export type ExploreMode = 'list' | 'map';

export interface MapExplorationDeps {
  host(): FirmwareExploreHost | undefined;
  release(): string | undefined;
  databases(): FirmwareDatabase[];
  /** Counts up when a database was built. */
  checks(): number;
  item(): ExploreItem | undefined;
  text(): string;
  open(item: ExploreItem): void;
  close(): void;
}

export type MapExploration = ReturnType<typeof createMapExploration>;

const sameFocus = (a: MapFocus, b: MapFocus) => JSON.stringify(a) === JSON.stringify(b);

export function createMapExploration(deps: MapExplorationDeps) {
  const [mode, setMode] = createSignal<ExploreMode>('list');
  const [focus, setFocus] = createSignal<MapFocus>(WHOLE_MAP, { equals: sameFocus });
  const [parameterId, setParameterId] = createSignal<string>();
  const [replay, setReplay] = createSignal(0);

  /** The processors whose database can be asked, as one value that changes only when they do. */
  const ready = createMemo(() =>
    deps
      .databases()
      .filter((database) => database.state === 'ready')
      .map((database) => database.cpu)
      .join(' '),
  );
  const asked = createMemo(() => {
    const host = deps.host();
    const sha256 = deps.release();
    const cpus = ready();
    return mode() === 'map' && host && sha256 && cpus ? { host, sha256, cpus, check: deps.checks() } : false;
  });
  const [maps] = createResource(asked, async (request) => ({
    sha256: request.sha256,
    atlas: codeAtlas(
      request.sha256,
      await Promise.all(
        (request.cpus.split(' ') as FirmwareCpu[]).map((cpu) => request.host.codeMap(request.sha256, cpu)),
      ),
    ),
  }));
  const atlas = createMemo(() => {
    const found = maps.error ? undefined : settled(maps);
    return found && found.sha256 === deps.release() ? found.atlas : undefined;
  });

  const [run] = createResource(
    () => {
      const host = deps.host();
      const sha256 = deps.release();
      const id = parameterId();
      return mode() === 'map' && host && sha256 && id ? { host, sha256, id, check: deps.checks() } : false;
    },
    async (request) => {
      const parameter = await request.host.parameter(request.sha256, request.id);
      return { ...request, highlight: parameter ? runHighlight(parameter, request.sha256) : undefined };
    },
  );
  const highlight = createMemo(() => {
    const found = run.error ? undefined : settled(run);
    return found && found.id === parameterId() && found.sha256 === deps.release() ? found.highlight : undefined;
  });

  const [found] = createResource(
    () => {
      const host = deps.host();
      const sha256 = deps.release();
      const text = deps.text().trim();
      return mode() === 'map' && host && sha256 && text ? { host, sha256, text, check: deps.checks() } : false;
    },
    async (request) => ({ ...request, matches: await request.host.matches(request.sha256, request.text) }),
  );
  const matches = createMemo(() => {
    const last = found.error ? undefined : settled(found);
    return last && last.sha256 === deps.release() && deps.text().trim() ? last.matches : undefined;
  });

  // another release starts from the whole map
  createComputed(
    on(
      () => deps.release(),
      () => {
        setFocus(WHOLE_MAP);
        setParameterId(undefined);
      },
      { defer: true },
    ),
  );
  // the selection of the list, or of a link on a page, is where the map is
  createEffect(
    on([() => deps.item(), atlas], ([item, known]) => {
      if (!known) return;
      const at = untrack(focus);
      if (item?.kind === 'parameter') {
        if (known.measured.some((parameter) => parameter.id === item.id)) setParameterId(item.id);
        setFocus(withinAtlas(at, known));
        return;
      }
      const selected = item && known.find(functionKey({ release: known.release, cpu: item.cpu, entry: item.entry }));
      if (selected) setFocus(focusOnFunction(selected));
      else setFocus(withinAtlas(at.level === 'function' ? goOut(at) : at, known));
    }),
  );

  /** Goes to a place; what was selected does not come along out of a function. */
  function move(next: MapFocus) {
    setFocus(next);
    if (next.level === 'function') deps.open({ kind: 'function', cpu: next.cpu, entry: next.entry });
    else if (deps.item()?.kind === 'function') deps.close();
  }

  return {
    mode,
    setMode,
    focus,
    atlas,
    highlight,
    matches,
    replay,
    parameterId,
    loading: () => maps.loading,
    failure: (): unknown => maps.error ?? run.error ?? found.error,
    chooseParameter(id: string | undefined) {
      setParameterId(id);
      setReplay((count) => count + 1);
    },
    replayParameter: () => setReplay((count) => count + 1),
    goInto: (target: MapTarget) => move(goInto(focus(), target)),
    goTo: move,
    /** One step back: first the open page, then the level. */
    goOut() {
      const at = focus();
      if (deps.item()) {
        deps.close();
        if (at.level === 'function') setFocus(goOut(at));
      } else move(goOut(at));
    },
  };
}

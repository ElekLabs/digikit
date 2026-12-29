// The list of a release, as one list for the keyboard: arrows, Page keys, Home and End move, Enter opens,
// Escape or Up from the first returns to the search field. Only the rows on screen are in the document.
import { For, Show, createEffect, createMemo, createSignal, onCleanup, onMount, untrack, type JSX } from 'solid-js';
import type { FirmwareCpu, FirmwareRow, FirmwareSectionId } from '@digi/workbench-core/host/firmware-index.ts';
import type { ExploreItem, ResultView } from './exploration';
import { SourceBadge, fullTitle, functionTitle } from './function-name';
import {
  HEADING_HEIGHT,
  ROW_HEIGHT,
  drawnRange,
  layoutOf,
  moveCursor,
  rowsPerView,
  rowsToDraw,
  scrollToShow,
  type Block,
} from './list-window';
import { processorName } from './processor-name';
import { itemKey, rowItem } from './row-items';

const titles: Record<FirmwareSectionId, string> = {
  parameters: 'Parameters',
  dsp: processorName.sharc,
  main: processorName.coldfire,
};

/** The view's height until it is measured. */
const VIEWPORT = 600;

export default function ResultList(props: {
  view: ResultView;
  /** The list answers an earlier question: shown dimmed, and it opens nothing. */
  stale: boolean;
  /** The processor asked for, if only one. */
  cpu?: FirmwareCpu;
  open?: ExploreItem;
  choose(item: ExploreItem): void;
  leave(): void;
  ref(element: HTMLElement): void;
}): JSX.Element {
  let list!: HTMLDivElement;
  const [scrollTop, setScrollTop] = createSignal(untrack(() => props.view.place.scrollTop));
  const [cursor, setCursor] = createSignal(untrack(() => props.view.place.cursor));
  const [viewport, setViewport] = createSignal(VIEWPORT);
  const head = createMemo(() => (props.view.loads(), props.view.pages.head()!), undefined, { equals: false });
  const layout = createMemo(() => layoutOf(head().sections));
  /** The one row in the tab order. */
  const tabRow = () => Math.max(0, Math.min(cursor(), layout().rows - 1));
  const row = (index: number) => (props.view.loads(), props.view.pages.row(index));
  const openKey = () => (props.open ? itemKey(props.open) : '');

  createEffect(() => {
    head();
    const [from, to] = drawnRange(layout(), scrollTop(), viewport());
    if (!props.stale && to > from) props.view.load(from, to);
  });
  const keep = (next: { cursor?: number; scrollTop?: number }) => Object.assign(props.view.place, next);
  const moveTo = (index: number) => {
    setCursor(index);
    keep({ cursor: index });
  };
  const scrolled = (top: number) => {
    setScrollTop(top);
    keep({ scrollTop: top });
  };

  onMount(() => {
    const measure = () => setViewport(list.clientHeight || VIEWPORT);
    const observer = new ResizeObserver(measure);
    observer.observe(list);
    onCleanup(() => observer.disconnect());
    // once the list is in the document, where it was left
    queueMicrotask(() => {
      measure();
      list.scrollTop = props.view.place.scrollTop;
    });
  });

  // in the list: the pointer is over it or the focus is inside
  let pointer = false;
  let focused = false;
  const hold = (now: { pointer?: boolean; focused?: boolean }) => {
    pointer = now.pointer ?? pointer;
    focused = now.focused ?? focused;
    props.view.hold?.(pointer || focused);
  };
  onCleanup(() => untrack(() => props.view).hold?.(false));

  /** Scrolls the row into view and gives it the focus. */
  function focusRow(index: number) {
    moveTo(index);
    const top = scrollToShow(layout(), index, list.scrollTop, viewport());
    list.scrollTop = top;
    scrolled(top);
    list.querySelector<HTMLElement>(`[data-row="${index}"]`)?.focus();
  }
  function choose(index: number) {
    const found = row(index);
    if (found && !props.stale) props.choose(rowItem(found, head().via));
  }
  function onKeyDown(event: KeyboardEvent) {
    const at = Number((event.target as HTMLElement).dataset.row ?? NaN);
    if (Number.isNaN(at)) return;
    const to = moveCursor(event.key, at, layout().rows, rowsPerView(viewport()));
    if (to === 'leave') props.leave();
    else if (event.key === 'Enter') choose(at);
    else if (to !== undefined) focusRow(to);
    else return;
    event.preventDefault();
  }

  /** Nothing is only found where a database could be asked. */
  const nothing = () => {
    const asked = head().databases.filter((database) => !props.cpu || database.cpu === props.cpu);
    const ready = asked.filter((database) => database.state === 'ready').length;
    if (!ready || layout().rows) return '';
    return ready === asked.length ? 'No results' : 'No results in ready databases';
  };

  function Option(option: { index: number; block: Block }): JSX.Element {
    const found = () => row(option.index);
    const selected = () => !!found() && itemKey(rowItem(found()!, null)) === openKey();
    return (
      <button
        type="button"
        role="option"
        class="explore-option"
        style={{
          top: `${HEADING_HEIGHT + (option.index - option.block.first) * ROW_HEIGHT}px`,
          height: `${ROW_HEIGHT}px`,
        }}
        data-row={option.index}
        aria-selected={selected()}
        aria-disabled={props.stale || !found()}
        aria-posinset={option.index - option.block.first + 1}
        aria-setsize={option.block.count}
        tabindex={option.index === tabRow() ? 0 : -1}
        onFocus={() => moveTo(option.index)}
        onClick={() => {
          // not every engine focuses a clicked button
          moveTo(option.index);
          choose(option.index);
        }}
      >
        <Show when={found()} fallback={<span class="explore-muted">…</span>}>
          {(item) => <RowText row={item()} cost={(props.view.loads(), props.view.cost?.(item()))} />}
        </Show>
      </button>
    );
  }

  function Section(section: { id: FirmwareSectionId }): JSX.Element {
    // a section that goes away keeps its last place until it is removed
    const block = createMemo<Block>((last) => layout().blocks.find((item) => item.id === section.id) ?? last!);
    const title = () => `${titles[section.id]} ${block().count.toLocaleString('en-US')}`;
    const drawn = createMemo(() => rowsToDraw(block(), scrollTop(), viewport(), tabRow()));
    return (
      <div
        role="group"
        aria-label={title()}
        class="explore-section"
        style={{ top: `${block().top}px`, height: `${block().height}px` }}
      >
        <div class="explore-group" aria-hidden="true" style={{ height: `${HEADING_HEIGHT}px` }}>
          {title()}
        </div>
        <For each={drawn()}>{(index) => <Option index={index} block={block()} />}</For>
      </div>
    );
  }

  return (
    <div
      ref={(element) => {
        list = element;
        props.ref(element);
      }}
      class="explore-list"
      classList={{ stale: props.stale }}
      role="listbox"
      tabindex={-1}
      aria-label="Results"
      onKeyDown={onKeyDown}
      onPointerEnter={() => hold({ pointer: true })}
      onPointerLeave={() => hold({ pointer: false })}
      onFocusIn={() => hold({ focused: true })}
      onFocusOut={(event) => hold({ focused: event.currentTarget.contains(event.relatedTarget as Node | null) })}
      onScroll={(event) => scrolled(event.currentTarget.scrollTop)}
    >
      <div class="explore-rows" style={{ height: `${layout().height}px` }}>
        <For each={layout().blocks.map((block) => block.id)}>{(id) => <Section id={id} />}</For>
      </div>
      <Show when={nothing()}>
        <p class="explore-note">{nothing()}</p>
      </Show>
    </div>
  );
}

function RowText(props: { row: FirmwareRow; cost?: { text: string; part: number } }): JSX.Element {
  return (
    <Show
      when={props.row.kind === 'function' && props.row}
      fallback={
        <Show when={props.row.kind === 'parameter' && props.row}>
          {(found) => (
            <>
              <span class="explore-option-name">
                <span>
                  {found().page} · {found().name}
                </span>
              </span>
              <span class="explore-option-aside">per {found().scope}</span>
            </>
          )}
        </Show>
      }
    >
      {(found) => (
        <>
          <span class="explore-option-name">
            <span title={fullTitle(found())}>{functionTitle(found())}</span>
            <SourceBadge of={found()} />
            <Show when={found().string}>
              <span class="explore-string" title={found().string!}>
                {found().string}
              </span>
            </Show>
          </span>
          <Show when={props.cost}>
            {(cost) => (
              <span class="explore-cost">
                <span class="explore-cost-bar" aria-hidden="true">
                  <span style={{ width: `${cost().part * 100}%` }} />
                </span>
                {cost().text}
              </span>
            )}
          </Show>
          <span class="explore-option-aside">{found().entry.toString(16)}</span>
        </>
      )}
    </Show>
  );
}

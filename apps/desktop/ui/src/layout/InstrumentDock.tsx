// The bottom dock (InstrumentDock.tsx): one or two sides of instruments (DockPane.tsx), docked under the page (it takes height from the page, which keeps its minimum), shown under every page. The height and the split between the
// panes are the dock owner's (dock.ts); a drag sets them as it goes and saves at the end. The instruments are drawn by the shell (`render`).
import { Show, createEffect, createSignal, onCleanup, type JSX } from 'solid-js';
import { DOCK_KEY_STEP, DOCK_MIN_PX, clampDock, dockAt, dockBasis, dockMax } from './dock-core';
import type { LayoutOwner as DockOwner } from './layout';
import DockPane from './DockPane';
import { SPLIT_MAX, SPLIT_MIN, type Instrument } from './dock-layout';

const SPLIT_STEP = 0.05;

export default function Dock(props: {
  dock: DockOwner;
  available(instrument: Instrument): boolean;
  render(instrument: Instrument): JSX.Element;
  onDragging(dragging: boolean): void;
}) {
  const { dock } = props;
  // measured: the work area the dock sits in (its limit) and the dock's own height (the browser's, after its floors)
  const [areaPx, setAreaPx] = createSignal(0);
  const [shownPx, setShownPx] = createSignal(0);
  // a drag shows at once; the owner (and so the saved layout) takes the value when the drag ends
  const [dragHeight, setDragHeight] = createSignal<number>();
  const [dragSplit, setDragSplit] = createSignal<number>();
  const [dragging, setDragging] = createSignal(false);
  let section: HTMLElement | undefined;
  let panes: HTMLDivElement | undefined;

  const height = () => dragHeight() ?? dock.height();
  const split = () => dragSplit() ?? dock.splitRatio();
  const drag = (on: boolean) => {
    setDragging(on);
    props.onDragging(on);
  };
  const nudge = (delta: number) => dock.setHeight(clampDock(shownPx() + delta, areaPx()));
  const nudgeSplit = (delta: number) => dock.setSplit(split() + delta);
  const observer = new ResizeObserver(() => {
    if (!section?.parentElement) return;
    setAreaPx(section.parentElement.clientHeight);
    setShownPx(section.getBoundingClientRect().height);
  });
  onCleanup(() => observer.disconnect());
  createEffect(() => {
    observer.disconnect();
    if (dock.open() && section?.parentElement) {
      observer.observe(section.parentElement);
      observer.observe(section);
    }
  });

  const isSplit = () => dock.sides().length === 2;
  // A step of the sides takes buttons away or moves them: after it the keyboard focus goes to the first of `targets` that is there, not to
  // the page.
  const focusFirst = (...targets: string[]) =>
    targets
      .map((target) => panes?.querySelector<HTMLElement>(target))
      .find((found) => found)
      ?.focus();
  const side = (index: 0 | 1) => `section[aria-label="Instrument pane ${index + 1}"]`;
  const arrow = (index: 0 | 1) => `${side(index)} [data-move]`;
  const shownTab = (index: 0 | 1) => `${side(index)} .dock-picker [aria-pressed="true"]`;
  const slot = (index: 0 | 1) => (
    <Show when={dock.sides()[index]}>
      {(shown) => (
        <DockPane
          index={index}
          side={shown()}
          split={isSplit()}
          canSplit={dock.canSplit(props.available)}
          available={props.available}
          onPick={(instrument) => dock.select(index, instrument)}
          onSplit={() => {
            dock.split(props.available);
            focusFirst(shownTab(1));
          }}
          onMove={() => {
            dock.move(index, props.available);
            // the split ended: the moved tab is the active one of the only side
            focusFirst(arrow(index), shownTab(0));
          }}
          onClose={() => {
            if (!isSplit()) return dock.setOpen(false);
            dock.unsplit();
            focusFirst(shownTab(0));
          }}
        >
          <Show when={shown().active} keyed>
            {(active) => props.render(active)}
          </Show>
        </DockPane>
      )}
    </Show>
  );

  return (
    <Show when={dock.open()}>
      <section
        class="workbench-dock"
        data-testid="instrument-dock"
        aria-label="Instruments"
        ref={section}
        style={{ 'flex-basis': dockBasis(height()), 'min-height': `${DOCK_MIN_PX}px` }}
      >
        <div
          class="dock-handle"
          role="separator"
          aria-orientation="horizontal"
          aria-label="Resize the dock"
          aria-valuemin={DOCK_MIN_PX}
          aria-valuemax={dockMax(areaPx())}
          aria-valuenow={Math.round(shownPx())}
          tabIndex={0}
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            e.currentTarget.setPointerCapture(e.pointerId);
            drag(true);
          }}
          onPointerMove={(e) => {
            if (dragging() && section)
              setDragHeight(dockAt(e.clientY, section.getBoundingClientRect().bottom, areaPx()));
          }}
          onPointerUp={() => {
            const px = dragHeight();
            if (dragging() && px !== undefined) dock.setHeight(px);
            setDragHeight(undefined);
            drag(false);
          }}
          onPointerCancel={() => {
            setDragHeight(undefined);
            drag(false);
          }}
          onDblClick={() => dock.setHeight(undefined)}
          onKeyDown={(e) => {
            if (e.key === 'ArrowUp') nudge(DOCK_KEY_STEP);
            else if (e.key === 'ArrowDown') nudge(-DOCK_KEY_STEP);
            else return;
            e.preventDefault();
          }}
        />
        <div class="dock-panes" classList={{ dragging: dragSplit() !== undefined }} ref={panes}>
          <div class="dock-slot" style={{ flex: isSplit() ? `0 0 ${split() * 100}%` : '1 1 0' }}>
            {slot(0)}
          </div>
          <Show when={isSplit()}>
            <div
              class="dock-divider"
              role="separator"
              aria-orientation="vertical"
              aria-label="Resize the panes"
              aria-valuemin={Math.round(SPLIT_MIN * 100)}
              aria-valuemax={Math.round(SPLIT_MAX * 100)}
              aria-valuenow={Math.round(split() * 100)}
              tabIndex={0}
              onPointerDown={(e) => {
                if (e.button !== 0) return;
                e.currentTarget.setPointerCapture(e.pointerId);
                setDragSplit(split());
              }}
              onPointerMove={(e) => {
                if (dragSplit() === undefined || !panes) return;
                const box = panes.getBoundingClientRect();
                setDragSplit(Math.min(SPLIT_MAX, Math.max(SPLIT_MIN, (e.clientX - box.left) / box.width)));
              }}
              onPointerUp={() => {
                const ratio = dragSplit();
                if (ratio !== undefined) dock.setSplit(ratio);
                setDragSplit(undefined);
              }}
              onPointerCancel={() => setDragSplit(undefined)}
              onDblClick={() => dock.setSplit(0.5)}
              onKeyDown={(e) => {
                if (e.key === 'ArrowLeft') nudgeSplit(-SPLIT_STEP);
                else if (e.key === 'ArrowRight') nudgeSplit(SPLIT_STEP);
                else return;
                e.preventDefault();
              }}
            />
            <div class="dock-slot" style={{ flex: '1 1 0' }}>
              {slot(1)}
            </div>
          </Show>
        </div>
      </section>
    </Show>
  );
}

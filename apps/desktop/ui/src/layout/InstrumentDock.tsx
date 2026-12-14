// The bottom dock (InstrumentDock.tsx): one or two panes of instruments above the status bar, shown under every page. The height and the split between the
// panes are the dock owner's (dock.ts); a drag sets them as it goes and saves at the end. The instruments are drawn by the shell (`render`).
import { Show, createSignal, onCleanup, onMount, type JSX } from 'solid-js';
import { DOCK_KEY_STEP, DOCK_MIN_PX, clampDock, dockAt, dockMax, startDock } from './dock-core';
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
  const [windowPx, setWindowPx] = createSignal(window.innerHeight);
  // a drag shows at once; the owner (and so the saved layout) takes the value when the drag ends
  const [dragHeight, setDragHeight] = createSignal<number>();
  const [dragSplit, setDragSplit] = createSignal<number>();
  const [dragging, setDragging] = createSignal(false);
  let section: HTMLElement | undefined;
  let panes: HTMLDivElement | undefined;

  const height = () => dragHeight() ?? startDock(dock.height(), windowPx());
  const split = () => dragSplit() ?? dock.splitRatio();
  const drag = (on: boolean) => {
    setDragging(on);
    props.onDragging(on);
  };
  const nudge = (delta: number) => dock.setHeight(clampDock(height() + delta, windowPx()));
  const nudgeSplit = (delta: number) => dock.setSplit(split() + delta);
  const onResize = () => setWindowPx(window.innerHeight);
  onMount(() => window.addEventListener('resize', onResize));
  onCleanup(() => window.removeEventListener('resize', onResize));

  const slot = (index: 0 | 1) => (
    <Show when={dock.panes()[index]} keyed>
      {(shown) => (
        <DockPane
          index={index}
          instrument={shown}
          available={props.available}
          canSplit={dock.panes().length === 1}
          onPick={(next) => dock.setPane(index, next)}
          onSplit={dock.split}
          onClose={() => (dock.panes().length === 1 ? dock.setOpen(false) : dock.closePane(index))}
        >
          {props.render(shown)}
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
        style={{ height: `${height()}px` }}
      >
        <div
          class="dock-handle"
          role="separator"
          aria-orientation="horizontal"
          aria-label="Resize the dock"
          aria-valuemin={DOCK_MIN_PX}
          aria-valuemax={dockMax(windowPx())}
          aria-valuenow={height()}
          tabIndex={0}
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            e.currentTarget.setPointerCapture(e.pointerId);
            drag(true);
          }}
          onPointerMove={(e) => {
            if (dragging() && section)
              setDragHeight(dockAt(e.clientY, section.getBoundingClientRect().bottom, windowPx()));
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
          <div class="dock-slot" style={{ flex: dock.panes().length === 2 ? `0 0 ${split() * 100}%` : '1 1 0' }}>
            {slot(0)}
          </div>
          <Show when={dock.panes().length === 2}>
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

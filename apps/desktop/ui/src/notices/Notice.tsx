// One notice as a slim strip above the stage: its text, its actions, Copy on an error, and a dismiss button. The notices are the owner's
// (notices.ts); progress is the status bar's.
import { For, Show, createEffect, createSignal, onCleanup, onMount } from 'solid-js';
import CopyErrorButton from '@digi/workbench-core/ui/components/CopyErrorButton.tsx';
import type { Notice as NoticeData, Notices } from './notices';
import './notice.css';

export function Notice(props: { notice: NoticeData; onDismiss(): void }) {
  return (
    <div
      class="notice"
      data-testid="notice"
      classList={{ [props.notice.tone]: true }}
      role={props.notice.tone === 'error' ? 'alert' : 'status'}
    >
      <span class="text">{props.notice.text}</span>
      <For each={props.notice.actions}>
        {(action) => (
          <button type="button" disabled={action.disabled?.()} onClick={action.run}>
            {action.label}
          </button>
        )}
      </For>
      <Show when={props.notice.tone === 'error'}>
        <CopyErrorButton class="tb" text={props.notice.text} />
      </Show>
      <button type="button" class="dismiss" aria-label="Dismiss" onClick={props.onDismiss}>
        ×
      </button>
    </div>
  );
}

/**
 * The notices strip. It is a manual popover, so it is in the top layer: a notice posted while a modal dialog is open (showModal) is painted
 * above the dialog, not behind it. Each change of the list shows it again, which makes it the newest top-layer element. A popover leaves the
 * flow, so the slot keeps the strip's place and height, and the popover is placed over the slot. The slot spans the width above the shell, so its
 * place changes with its size or the window's: a ResizeObserver on the slot and the strip, and the window's resize, place the strip again.
 */
export default function Notices(props: { notices: Notices }) {
  let slot: HTMLDivElement | undefined;
  let strip: HTMLDivElement | undefined;
  const [height, setHeight] = createSignal(0);
  const place = () => {
    if (!slot || !strip) return;
    const box = slot.getBoundingClientRect();
    strip.style.top = `${box.top}px`;
    strip.style.left = `${box.left}px`;
    strip.style.width = `${box.width}px`;
    setHeight(strip.offsetHeight);
  };
  const observer = new ResizeObserver(place);
  window.addEventListener('resize', place);
  onCleanup(() => {
    observer.disconnect();
    window.removeEventListener('resize', place);
  });
  onMount(() => {
    if (slot) observer.observe(slot);
    if (strip) observer.observe(strip);
  });
  // every change of the list shows the strip again (newest in the top layer); an empty list hides it
  createEffect(() => {
    const any = props.notices.list().length > 0;
    if (!strip) return;
    if (strip.matches(':popover-open')) strip.hidePopover();
    if (!any) return setHeight(0);
    strip.showPopover();
    place();
  });
  return (
    <div ref={slot} class="notices-slot" style={{ height: `${height()}px` }}>
      <div ref={strip} class="notices" popover="manual">
        <For each={props.notices.list()}>
          {(notice) => <Notice notice={notice} onDismiss={() => props.notices.dismiss(notice.id)} />}
        </For>
      </div>
    </div>
  );
}

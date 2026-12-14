// A popover in the top layer (the HTML `popover` attribute: light dismiss, Escape), placed under or beside its anchor from
// getBoundingClientRect when it opens, when the window resizes or scrolls and when the popover's size changes.
import { createEffect, onCleanup, type JSX } from 'solid-js';
import { MENU_POPOVER_CLASS } from './menu-open.ts';
import { placePopover, type Placement } from './popover-position.ts';
import './menu.css';

export default function Popover(props: {
  id?: string;
  open: boolean;
  anchor: HTMLElement | undefined;
  placement?: Placement;
  label?: string;
  class?: string;
  onOpenChange(open: boolean): void;
  ref?: (node: HTMLDivElement) => void;
  children: JSX.Element;
}) {
  let node: HTMLDivElement | undefined;
  const place = () => {
    const anchor = props.anchor;
    if (!node || !anchor) return;
    const a = anchor.getBoundingClientRect();
    const { left, top } = placePopover(
      { left: a.left, top: a.top, width: a.width, height: a.height },
      { width: node.offsetWidth, height: node.offsetHeight },
      { width: window.innerWidth, height: window.innerHeight },
      props.placement ?? 'below',
    );
    node.style.left = `${left}px`;
    node.style.top = `${top}px`;
  };
  createEffect(() => {
    if (!node) return;
    const shown = node.matches(':popover-open');
    if (props.open && !shown) {
      node.showPopover();
      place();
    } else if (!props.open && shown) node.hidePopover();
  });
  // while open: follow the window (resize, any scroll) and the popover's own size (its content changes)
  createEffect(() => {
    if (!props.open || !node) return;
    const onMove = () => place();
    window.addEventListener('resize', onMove);
    window.addEventListener('scroll', onMove, { capture: true, passive: true });
    const observer = new ResizeObserver(onMove);
    observer.observe(node);
    onCleanup(() => {
      window.removeEventListener('resize', onMove);
      window.removeEventListener('scroll', onMove, { capture: true });
      observer.disconnect();
    });
  });
  return (
    <div
      ref={(el) => {
        node = el;
        props.ref?.(el);
      }}
      id={props.id}
      popover="auto"
      class={`${MENU_POPOVER_CLASS} ${props.class ?? ''}`}
      aria-label={props.label}
      onToggle={(e) => props.onOpenChange((e as ToggleEvent).newState === 'open')}
    >
      {props.children}
    </div>
  );
}

// A button that opens a menu in a popover below it. Escape or a chosen item closes it and returns focus to the button.
import { createSignal, createUniqueId, type Component, type JSX } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import Menu from './Menu.tsx';
import type { MenuItem } from './menu-item.ts';
import Popover from './Popover.tsx';
import './menu.css';

export interface MenuButtonApi {
  open(): void;
  close(): void;
}

export default function MenuButton(props: {
  /** The button's content. */
  children: JSX.Element;
  items: MenuItem[];
  /** Shown above the items, inside the popover (not a menu item). */
  header?: JSX.Element;
  label: string;
  title?: string;
  class?: string;
  /** What draws the button: a control that passes its attributes to a `<button>` (the design system's `Button`). */
  as?: Component<JSX.ButtonHTMLAttributes<HTMLButtonElement>>;
  /** The button does nothing (a target locked by a running job). */
  disabled?: boolean;
  api?: (api: MenuButtonApi) => void;
  onTrigger?: (button: HTMLButtonElement) => void;
}) {
  let button: HTMLButtonElement | undefined;
  let menuNode: HTMLDivElement | undefined;
  const [open, setOpen] = createSignal(false);
  const popoverId = `menu-${createUniqueId()}`;
  // the trigger is the popover's native invoker: the browser keeps it out of light dismiss and toggles atomically, so a click on the
  // trigger of an open menu closes it and never reopens it. The toggle event is the one source of `open`.
  let keyboardOpen = false;
  const focusFirst = () => menuNode?.querySelector<HTMLElement>('.menu-row:not([aria-disabled])')?.focus();
  const show = (viaKeyboard: boolean) => {
    setOpen(true);
    if (viaKeyboard) queueMicrotask(focusFirst);
  };
  const close = () => {
    setOpen(false);
    button?.focus();
  };
  props.api?.({ open: () => show(false), close });
  return (
    <>
      <Dynamic
        component={props.as ?? 'button'}
        type="button"
        ref={(el: HTMLButtonElement) => {
          button = el;
          el.setAttribute('popovertarget', popoverId);
          el.setAttribute('popovertargetaction', 'toggle');
          props.onTrigger?.(el);
        }}
        class={props.class}
        title={props.title}
        disabled={props.disabled}
        aria-label={props.label}
        aria-haspopup="menu"
        aria-expanded={open()}
        onClick={(e: MouseEvent) => (keyboardOpen = e.detail === 0)}
        onKeyDown={(e: KeyboardEvent) => {
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
            e.preventDefault();
            show(true);
          }
        }}
      >
        {props.children}
      </Dynamic>
      <Popover
        id={popoverId}
        open={open()}
        anchor={button}
        class="menu-popover"
        label={props.label}
        onOpenChange={(next) => {
          if (next === open()) return;
          setOpen(next);
          if (next && keyboardOpen) queueMicrotask(focusFirst);
          keyboardOpen = false;
          if (
            !next &&
            (!document.activeElement ||
              document.activeElement === document.body ||
              menuNode?.contains(document.activeElement))
          )
            button?.focus();
        }}
      >
        {props.header}
        <Menu items={props.items} label={props.label} onDone={close} onClose={close} ref={(el) => (menuNode = el)} />
      </Popover>
    </>
  );
}

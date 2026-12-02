// A menu: rows with a check column, a label, a shortcut or detail and a chevron. Roving focus (arrows, Home, End, Enter, Space, a letter),
// Right opens a submenu and Left closes it. A submenu is a nested popover beside its row; it opens after a short hover.
import { For, Match, Show, Switch, createSignal, onCleanup, type JSX } from 'solid-js';
import { isNavigable, type MenuItem } from './menu-item.ts';
import { firstIndex, lastIndex, nextIndex, previousIndex, typeaheadIndex } from './menu-navigation.ts';
import { menuKeyAction } from './menu-keys.ts';
import Popover from './Popover.tsx';
import './menu.css';

const HOVER_OPEN_MS = 150;

export default function Menu(props: {
  items: MenuItem[];
  label?: string;
  /** An item ran: close the whole chain of menus. */
  onDone(): void;
  /** Close this level (Escape, or Left in a submenu). */
  onClose(): void;
  /** This menu is nested in a row of another menu: it consumes the keys it does not use. */
  isSubmenu?: boolean;
  ref?: (node: HTMLDivElement) => void;
}): JSX.Element {
  const rows: (HTMLButtonElement | undefined)[] = [];
  const subs: (HTMLDivElement | undefined)[] = [];
  const [openSub, setOpenSub] = createSignal<number>();
  const [active, setActive] = createSignal(-1);
  let timer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(timer));

  const focusRow = (index: number) => {
    if (index < 0) return;
    setActive(index);
    rows[index]?.focus();
  };
  const closeSub = (focus: boolean) => {
    const index = openSub();
    setOpenSub(undefined);
    if (focus && index !== undefined) rows[index]?.focus();
  };
  const openSubmenu = (index: number, focus: boolean) => {
    setOpenSub(index);
    // the nested menu is in the top layer after this tick; the keyboard goes into it, the pointer stays on its row
    if (focus) queueMicrotask(() => subs[index]?.querySelector<HTMLElement>('.menu-row:not([aria-disabled])')?.focus());
  };
  const choose = (index: number, viaKeyboard = false) => {
    const item = props.items[index];
    if (!item || !isNavigable(item)) return;
    if (item.kind === 'submenu') {
      openSubmenu(index, viaKeyboard);
      return;
    }
    if (item.kind === 'action') item.run();
    else if (item.kind === 'check') item.toggle();
    props.onDone();
  };
  const hover = (index: number) => {
    clearTimeout(timer);
    focusRow(index);
    const item = props.items[index];
    if (item?.kind === 'submenu' && isNavigable(item)) {
      if (openSub() !== index) timer = setTimeout(() => openSubmenu(index, false), HOVER_OPEN_MS);
    } else if (openSub() !== undefined) timer = setTimeout(() => closeSub(false), HOVER_OPEN_MS);
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const items = props.items;
    const { action, stop } = menuKeyAction(e.key, { item: items[active()], isSubmenu: !!props.isSubmenu });
    let acted = true;
    switch (action) {
      case 'next':
        focusRow(nextIndex(items, active()));
        break;
      case 'prev':
        focusRow(previousIndex(items, active()));
        break;
      case 'first':
        focusRow(firstIndex(items));
        break;
      case 'last':
        focusRow(lastIndex(items));
        break;
      case 'activate':
        choose(active(), true);
        break;
      case 'openSubmenu':
        choose(active(), true);
        break;
      case 'closeSubmenu':
        props.onClose();
        break;
      case 'closeAll':
        // Tab: close the chain; the event goes on so focus moves naturally
        props.onDone();
        acted = e.key !== 'Tab';
        break;
      case 'typeahead': {
        const hit = typeaheadIndex(items, active(), e.key);
        if (hit >= 0) focusRow(hit);
        else acted = false;
        break;
      }
      default:
        acted = false;
    }
    if (acted) e.preventDefault();
    if (acted || stop) e.stopPropagation();
  };

  return (
    <div class="menu" role="menu" aria-label={props.label} ref={(el) => props.ref?.(el)} onKeyDown={onKeyDown}>
      <For each={props.items}>
        {(item, index) => (
          <Switch>
            <Match when={item.kind === 'separator'}>
              <div class="menu-separator" role="separator" />
            </Match>
            <Match when={item.kind === 'header'}>
              <div class="menu-header" role="presentation">
                {'label' in item ? item.label : ''}
              </div>
            </Match>
            <Match when={item.kind === 'info'}>
              <div class="menu-info" role="presentation">
                {'label' in item ? item.label : ''}
                <Show when={item.kind === 'info' && item.detail}>
                  <span class="menu-info-detail">{item.kind === 'info' ? item.detail : ''}</span>
                </Show>
              </div>
            </Match>
            <Match when={item.kind === 'action' || item.kind === 'check' || item.kind === 'submenu'}>
              <>
                <button
                  type="button"
                  ref={(el) => (rows[index()] = el)}
                  class="menu-row"
                  role={item.kind === 'check' ? 'menuitemcheckbox' : 'menuitem'}
                  aria-checked={item.kind === 'check' ? item.checked : undefined}
                  aria-haspopup={item.kind === 'submenu' ? 'menu' : undefined}
                  aria-expanded={item.kind === 'submenu' ? openSub() === index() : undefined}
                  aria-disabled={isNavigable(item) ? undefined : true}
                  tabIndex={active() === index() || (active() < 0 && index() === firstIndex(props.items)) ? 0 : -1}
                  onMouseEnter={() => isNavigable(item) && hover(index())}
                  onFocus={() => setActive(index())}
                  onClick={() => choose(index())}
                >
                  <span class="menu-mark" aria-hidden="true">
                    {item.kind === 'check' && item.checked ? '✓' : ''}
                  </span>
                  <span class="menu-label">{'label' in item ? item.label : ''}</span>
                  <span class="menu-aside">
                    {item.kind === 'action'
                      ? item.shortcut
                      : item.kind === 'submenu' || item.kind === 'check'
                        ? item.detail
                        : ''}
                  </span>
                  <span class="menu-chevron" aria-hidden="true">
                    {item.kind === 'submenu' ? '›' : ''}
                  </span>
                </button>
                <Show when={item.kind === 'submenu' && item}>
                  {(sub) => (
                    <Popover
                      open={openSub() === index()}
                      anchor={rows[index()]}
                      placement="right"
                      class="menu-popover"
                      label={sub().kind === 'submenu' ? sub().label : undefined}
                      onOpenChange={(open) => !open && openSub() === index() && setOpenSub(undefined)}
                    >
                      <Menu
                        items={sub().kind === 'submenu' ? (sub() as Extract<MenuItem, { kind: 'submenu' }>).items : []}
                        label={sub().kind === 'submenu' ? sub().label : undefined}
                        onDone={props.onDone}
                        isSubmenu
                        onClose={() => closeSub(true)}
                        ref={(el) => (subs[index()] = el)}
                      />
                    </Popover>
                  )}
                </Show>
              </>
            </Match>
          </Switch>
        )}
      </For>
    </div>
  );
}

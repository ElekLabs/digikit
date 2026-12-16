// A menu: rows with a check column, a label, a shortcut or detail and a chevron. Roving focus (arrows, Home, End, Enter, Space, a letter),
// Right opens a submenu and Left closes it. A submenu is a nested popover beside its row; it opens after a short hover.
import { Index, Match, Show, Switch, createSignal, onCleanup, type JSX } from 'solid-js';
import { isNavigable, type MenuItem } from './menu-item.ts';
import { firstIndex, lastIndex, nextIndex, previousIndex, typeaheadIndex } from './menu-navigation.ts';
import { menuKeyAction } from './menu-keys.ts';
import Popover from './Popover.tsx';
import './menu.css';

const HOVER_OPEN_MS = 150;

/** The fields a row shows, flat, so the row's bindings read one item whatever its kind. */
function rowView(item: MenuItem) {
  return {
    kind: item.kind,
    label: 'label' in item ? item.label : '',
    title: 'title' in item ? item.title : undefined,
    detail: item.kind === 'action' || item.kind === 'info' ? item.detail : undefined,
    checked: item.kind === 'check' && item.checked,
    aside: item.kind === 'action' ? item.shortcut : item.kind === 'submenu' || item.kind === 'check' ? item.detail : '',
    items: item.kind === 'submenu' ? item.items : ([] as MenuItem[]),
  };
}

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
      case 'ignore':
        acted = false;
    }
    if (acted) e.preventDefault();
    if (acted || stop) e.stopPropagation();
  };

  return (
    // oxlint-disable-next-line jsx-a11y/interactive-supports-focus -- keys of the focused row bubble to the menu (roving focus on the rows)
    <div class="menu" role="menu" aria-label={props.label} ref={(el) => props.ref?.(el)} onKeyDown={onKeyDown}>
      {/* Index, not For: an items list is rebuilt whenever a signal it reads ticks, and a keyed row would be replaced under the pointer
          (hover lost, the click landing on a removed node). A row stays, its fields follow the item at its position. */}
      <Index each={props.items}>
        {(item, index) => {
          const row = () => rowView(item());
          return (
            <Switch>
              <Match when={row().kind === 'separator'}>
                <hr class="menu-separator" />
              </Match>
              <Match when={row().kind === 'header'}>
                <div class="menu-header" role="presentation">
                  {row().label}
                </div>
              </Match>
              <Match when={row().kind === 'info'}>
                <div class="menu-info" role="presentation">
                  {row().label}
                  <Show when={row().detail}>
                    <span class="menu-info-detail">{row().detail}</span>
                  </Show>
                </div>
              </Match>
              <Match when={row().kind === 'action' || row().kind === 'check' || row().kind === 'submenu'}>
                <>
                  <button
                    type="button"
                    ref={(el) => (rows[index] = el)}
                    class="menu-row"
                    title={row().title}
                    classList={{ 'menu-row-described': row().kind === 'action' && !!row().detail }}
                    role={row().kind === 'check' ? 'menuitemcheckbox' : 'menuitem'}
                    aria-checked={row().kind === 'check' ? row().checked : undefined}
                    aria-haspopup={row().kind === 'submenu' ? 'menu' : undefined}
                    aria-expanded={row().kind === 'submenu' ? openSub() === index : undefined}
                    aria-disabled={isNavigable(item()) ? undefined : true}
                    tabIndex={active() === index || (active() < 0 && index === firstIndex(props.items)) ? 0 : -1}
                    onMouseEnter={() => isNavigable(item()) && hover(index)}
                    onFocus={() => setActive(index)}
                    onClick={() => choose(index)}
                  >
                    <span class="menu-mark" aria-hidden="true">
                      {row().checked ? '✓' : ''}
                    </span>
                    <span class="menu-label">
                      {row().label}
                      <Show when={row().kind === 'action' && row().detail}>
                        <span class="menu-description">{row().detail}</span>
                      </Show>
                    </span>
                    <span class="menu-aside">{row().aside}</span>
                    <span class="menu-chevron" aria-hidden="true">
                      {row().kind === 'submenu' ? '›' : ''}
                    </span>
                  </button>
                  <Show when={row().kind === 'submenu'}>
                    <Popover
                      open={openSub() === index}
                      anchor={rows[index]}
                      placement="right"
                      class="menu-popover"
                      label={row().label}
                      onOpenChange={(open) => !open && openSub() === index && setOpenSub(undefined)}
                    >
                      <Menu
                        items={row().items}
                        label={row().label}
                        onDone={props.onDone}
                        isSubmenu
                        onClose={() => closeSub(true)}
                        ref={(el) => (subs[index] = el)}
                      />
                    </Popover>
                  </Show>
                </>
              </Match>
            </Switch>
          );
        }}
      </Index>
    </div>
  );
}

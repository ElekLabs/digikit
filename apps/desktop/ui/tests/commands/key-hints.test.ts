// The shortcut hints: when they show (the hold, the cancels, the setting, the platform's modifier), which shortcut a control shows for the
// held modifiers, and how the caps are placed. Pure logic over fake timers.
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import {
  HINT_DELAY_MS,
  createKeyHints,
  hintFor,
  idsOf,
  placeCaps,
  type HeldModifiers,
  type ModifierEvent,
} from '../../src/commands/key-hints';
import { at } from '@digi/workbench-core/tests/at.ts';

const ev = (key: string, flags: Partial<ModifierEvent> = {}): ModifierEvent => ({
  key,
  metaKey: false,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  ...flags,
});

function setup(platform: 'macos' | 'windows' = 'macos', enabled = () => true) {
  const calls: (HeldModifiers | undefined)[] = [];
  const machine = createKeyHints({ platform, enabled, onChange: (h) => calls.push(h) });
  const press = platform === 'macos' ? { metaKey: true } : { ctrlKey: true };
  const mod = platform === 'macos' ? 'Meta' : 'Control';
  return { calls, machine, press, mod };
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe('when the hints show', () => {
  test('holding the modifier past the delay shows them', () => {
    const { calls, machine, press, mod } = setup();
    machine.keydown(ev(mod, press));
    vi.advanceTimersByTime(HINT_DELAY_MS - 1);
    expect(calls).toEqual([]);
    vi.advanceTimersByTime(1);
    expect(calls).toEqual([{ shift: false, alt: false }]);
  });

  test('releasing before the delay never shows them', () => {
    const { calls, machine, press, mod } = setup();
    machine.keydown(ev(mod, press));
    vi.advanceTimersByTime(HINT_DELAY_MS - 10);
    machine.keyup(ev(mod));
    vi.advanceTimersByTime(1000);
    expect(calls).toEqual([]);
  });

  test('releasing the modifier hides them at once', () => {
    const { calls, machine, press, mod } = setup();
    machine.keydown(ev(mod, press));
    vi.advanceTimersByTime(HINT_DELAY_MS);
    machine.keyup(ev(mod));
    expect(calls).toEqual([{ shift: false, alt: false }, undefined]);
  });

  test('another key during the hold cancels, also before the delay', () => {
    const { calls, machine, press, mod } = setup();
    machine.keydown(ev(mod, press));
    machine.keydown(ev('s', press));
    vi.advanceTimersByTime(1000);
    expect(calls).toEqual([]);
    // and the same hold does not start over, but the next one does
    machine.keyup(ev('s', press));
    machine.keyup(ev(mod));
    machine.keydown(ev(mod, press));
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(calls).toEqual([{ shift: false, alt: false }]);
  });

  test('another key while they show hides them', () => {
    const { calls, machine, press, mod } = setup();
    machine.keydown(ev(mod, press));
    vi.advanceTimersByTime(HINT_DELAY_MS);
    machine.keydown(ev('r', press));
    expect(calls.at(-1)).toBeUndefined();
  });

  test('after a focus loss (the keyup went to another app), coming back and holding the modifier shows them', () => {
    const { calls, machine, press, mod } = setup();
    machine.keydown(ev(mod, press));
    machine.cancel();
    machine.focus();
    machine.keydown(ev(mod, press));
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(calls).toEqual([{ shift: false, alt: false }]);
  });

  test('Fn and Hyper are modifiers: pressing one during the hold does not cancel it', () => {
    const { calls, machine, press, mod } = setup();
    machine.keydown(ev(mod, press));
    machine.keydown(ev('Fn', press));
    machine.keydown(ev('Hyper', press));
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(calls).toEqual([{ shift: false, alt: false }]);
  });

  test('a mouse press or a lost focus (cancel) hides them and keeps them away until the next hold', () => {
    const { calls, machine, press, mod } = setup();
    machine.keydown(ev(mod, press));
    vi.advanceTimersByTime(HINT_DELAY_MS);
    machine.cancel();
    expect(calls).toEqual([{ shift: false, alt: false }, undefined]);
    machine.keydown(ev(mod, press));
    vi.advanceTimersByTime(1000);
    expect(calls).toHaveLength(2);
    machine.keyup(ev(mod));
    machine.keydown(ev(mod, press));
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(calls).toHaveLength(3);
  });

  test('a repeat of the modifier keydown does not restart the delay', () => {
    const { calls, machine, press, mod } = setup();
    machine.keydown(ev(mod, press));
    vi.advanceTimersByTime(300);
    machine.keydown(ev(mod, press));
    vi.advanceTimersByTime(100);
    expect(calls).toHaveLength(1);
  });

  test('the setting off means they never show', () => {
    let on = false;
    const { calls, machine, press, mod } = setup('macos', () => on);
    machine.keydown(ev(mod, press));
    vi.advanceTimersByTime(2000);
    expect(calls).toEqual([]);
    on = true;
    machine.keyup(ev(mod));
    machine.keydown(ev(mod, press));
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(calls).toHaveLength(1);
  });
});

describe('the modifier of the platform', () => {
  test('on macOS it is Command: Control alone does nothing', () => {
    const { calls, machine } = setup('macos');
    machine.keydown(ev('Control', { ctrlKey: true }));
    vi.advanceTimersByTime(1000);
    expect(calls).toEqual([]);
  });

  test('on Windows it is Control: Meta alone does nothing', () => {
    const { calls, machine } = setup('windows');
    machine.keydown(ev('Meta', { metaKey: true }));
    vi.advanceTimersByTime(1000);
    expect(calls).toEqual([]);
    machine.keyup(ev('Meta'));
    machine.keydown(ev('Control', { ctrlKey: true }));
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(calls).toEqual([{ shift: false, alt: false }]);
  });

  test('Shift and Alt are allowed, and a change while they show updates them', () => {
    const { calls, machine, press, mod } = setup();
    machine.keydown(ev(mod, press));
    machine.keydown(ev('Shift', { ...press, shiftKey: true }));
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(calls).toEqual([{ shift: true, alt: false }]);
    machine.keydown(ev('Alt', { ...press, shiftKey: true, altKey: true }));
    machine.keyup(ev('Shift', { ...press, altKey: true }));
    expect(calls.slice(1)).toEqual([
      { shift: true, alt: true },
      { shift: false, alt: true },
    ]);
  });
});

describe('which shortcut a control shows', () => {
  const none: HeldModifiers = { shift: false, alt: false };
  const shift: HeldModifiers = { shift: true, alt: false };
  const alt: HeldModifiers = { shift: false, alt: true };
  const both: HeldModifiers = { shift: true, alt: true };
  const acc = (
    id: Parameters<typeof hintFor>[0][number],
    held: HeldModifiers,
    platform: 'macos' | 'windows' = 'macos',
  ) => hintFor([id], held, platform)?.accelerator;

  test('the primary modifier alone shows every shortcut, with its full chord', () => {
    expect(acc('sidebar', none)).toBe('CmdOrCtrl+0');
    expect(acc('inspector', none)).toBe('CmdOrCtrl+Alt+0');
    expect(acc('reload', none)).toBeDefined();
    expect(acc('cold-boot', none)).toBeDefined();
    expect(acc('rebuild-modules', none, 'windows')).toBeDefined();
  });

  test('more held modifiers narrow the set to the shortcuts that include them all', () => {
    expect(acc('sidebar', alt)).toBeUndefined();
    expect(acc('inspector', alt)).toBe('CmdOrCtrl+Alt+0');
    expect(acc('cold-boot', alt)).toBeDefined();
    expect(acc('reload', shift)).toBeUndefined();
    expect(acc('rebuild-modules', shift, 'windows')).toBeDefined();
    expect(acc('inspector', both)).toBeUndefined();
  });

  test("Rebuild Modules shows on the main button, which runs it: the marking is the control's own command", () => {
    const main = { dataset: { shortcut: 'rebuild-modules' } };
    expect(idsOf(main)).toEqual(['rebuild-modules']);
    expect(hintFor(idsOf(main), { shift: true, alt: false }, 'macos')).toBeDefined();
    // its dropdown arrow carries no marking
    expect(idsOf({ dataset: {} })).toEqual([]);
  });

  test('a control that holds several commands shows the closest match once', () => {
    const workspace = ['save', 'open', 'new', 'save-as'] as const;
    expect(hintFor(workspace, none, 'macos')?.id).toBe('save');
    expect(hintFor(workspace, shift, 'macos')?.id).toBe('save-as');
    expect(hintFor(workspace, alt, 'macos')).toBeUndefined();
    // fewest extra modifiers wins over the list order
    expect(hintFor(['save-as', 'save'], none, 'macos')?.id).toBe('save');
  });
});

describe('placing the caps', () => {
  const viewport = { width: 400, height: 300 };
  test('a cap hangs below its control, centred', () => {
    const [spot] = placeCaps([{ centerX: 100, bottom: 40, width: 40, height: 26 }], viewport);
    expect(spot).toEqual({ left: 80, top: 43 });
  });

  test('caps that overlap on a row are pushed apart, in order', () => {
    const boxes = [
      { centerX: 100, bottom: 40, width: 40, height: 26 },
      { centerX: 110, bottom: 40, width: 40, height: 26 },
    ];
    const placed = placeCaps(boxes, viewport);
    expect(at(placed, 0).left + 40).toBeLessThanOrEqual(at(placed, 1).left);
  });

  test('a cap stays inside the window', () => {
    const spots = placeCaps(
      [
        { centerX: 2, bottom: 10, width: 40, height: 26 },
        { centerX: 399, bottom: 10, width: 40, height: 26 },
        { centerX: 200, bottom: 299, width: 40, height: 26 },
      ],
      viewport,
    );
    expect(at(spots, 0).left).toBeGreaterThanOrEqual(0);
    expect(at(spots, 1).left + 40).toBeLessThanOrEqual(400);
    expect(at(spots, 2).top + 26).toBeLessThanOrEqual(300);
  });
});

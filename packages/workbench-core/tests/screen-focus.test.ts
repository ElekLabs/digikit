// The screen focus owner (packages/workbench-core/ui/screen/screen-focus.ts): enter, exit and the scope that ends it.
import { expect, it } from 'vitest';
import { createRoot, createSignal } from 'solid-js';
import { createScreenFocus } from '../ui/screen/screen-focus.ts';

it('enters, exits and toggles', () => {
  createRoot((dispose) => {
    const f = createScreenFocus(() => 'scope-a');
    expect(f.focused()).toBe(false);
    f.enter();
    expect(f.focused()).toBe(true);
    f.exit();
    expect(f.focused()).toBe(false);
    f.toggle();
    expect(f.focused()).toBe(true);
    f.toggle();
    expect(f.focused()).toBe(false);
    dispose();
  });
});

it('a change of device or leaving the page ends the focus; with no scope it cannot start', () => {
  createRoot((dispose) => {
    const [scope, setScope] = createSignal<string | undefined>('scope-a');
    const f = createScreenFocus(scope);
    f.enter();
    setScope('scope-b');
    expect(f.focused()).toBe(false);
    f.enter();
    setScope(undefined);
    expect(f.focused()).toBe(false);
    f.enter();
    expect(f.focused()).toBe(false);
    setScope('scope-b');
    expect(f.focused()).toBe(false);
    dispose();
  });
});

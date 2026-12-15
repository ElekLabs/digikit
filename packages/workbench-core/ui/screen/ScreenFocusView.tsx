import { createSignal, onCleanup, onMount, type JSX } from 'solid-js';
import DeviceScreen, { SCREEN_HEIGHT, SCREEN_WIDTH } from './DeviceScreen.tsx';
import { fitIntegerScale } from './screen-scale.ts';
import type { ScreenFrame } from './screen-frame.ts';
import './device-screen.css';

/** The device screen enlarged to fill its container at the largest whole-pixel scale. Click restores. */
export default function ScreenFocusView(props: { source: ScreenFrame; onRestore: () => void }): JSX.Element {
  let area: HTMLDivElement | undefined;
  const [scale, setScale] = createSignal(1);
  onMount(() => {
    if (!area) return;
    const measure = () => {
      const box = area!.getBoundingClientRect();
      setScale(
        fitIntegerScale({ width: box.width, height: box.height }, { width: SCREEN_WIDTH, height: SCREEN_HEIGHT }),
      );
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(area);
    onCleanup(() => observer.disconnect());
  });
  return (
    <div class="screen-focus">
      <div ref={area} class="screen-focus-area">
        <button type="button" class="screen-focus-button" aria-label="Restore screen size" onClick={props.onRestore}>
          <DeviceScreen
            source={props.source}
            class="screen-focus-canvas"
            style={{ width: `${scale() * SCREEN_WIDTH}px`, height: `${scale() * SCREEN_HEIGHT}px` }}
          />
        </button>
      </div>
      <p class="screen-focus-hint">Click or press Esc to restore.</p>
    </div>
  );
}

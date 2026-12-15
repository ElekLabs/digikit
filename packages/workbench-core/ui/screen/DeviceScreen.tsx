import { createEffect, type JSX } from 'solid-js';
import { drawFrame } from '../../src/runtime/runtime.ts';
import type { ScreenFrame } from './screen-frame.ts';

export const SCREEN_WIDTH = 128;
export const SCREEN_HEIGHT = 64;

/** One canvas showing the current frame of a ScreenFrame. */
export default function DeviceScreen(props: {
  source: ScreenFrame;
  class?: string;
  style?: JSX.CSSProperties;
}): JSX.Element {
  let canvas: HTMLCanvasElement | undefined;
  createEffect(() => {
    const frame = props.source.frame();
    if (!canvas) return;
    if (frame) drawFrame(canvas, frame);
    else canvas.getContext('2d')?.clearRect(0, 0, SCREEN_WIDTH, SCREEN_HEIGHT);
  });
  return (
    <canvas
      ref={canvas}
      class={props.class}
      style={props.style}
      width={SCREEN_WIDTH}
      height={SCREEN_HEIGHT}
      aria-label="128 by 64 OLED display"
    />
  );
}

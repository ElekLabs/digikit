import { createSignal, type Accessor } from 'solid-js';

export interface ScreenFrame {
  /** The current OLED frame (1024 bytes, the emulator's layout); undefined = blank. */
  frame: Accessor<Uint8Array | undefined>;
  show(frame: Uint8Array): void;
  clear(): void;
}

/** The frame source the faceplate screen and the enlarged screen both draw from. */
export function createScreenFrame(): ScreenFrame {
  // equals: false, because the same buffer can be shown again with new contents
  const [frame, setFrame] = createSignal<Uint8Array | undefined>(undefined, { equals: false });
  return { frame, show: (f) => setFrame(f), clear: () => setFrame(undefined) };
}

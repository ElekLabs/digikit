// The pointer on the map's surface: moves, drags, clicks and the wheel, told apart.
export interface PointerEvents {
  moved(x: number, y: number): void;
  left(): void;
  clicked(x: number, y: number): void;
  dragged(dx: number, dy: number): void;
  wheeled(factor: number, x: number, y: number): void;
  out(): void;
}

/** Less movement than this is a click. */
const DRAG = 4;
const RIGHT = 2;
const BACK = 3;

/** Returns what takes the listeners away again. */
export function listenPointer(element: HTMLElement, events: PointerEvents): () => void {
  let down: { x: number; y: number; dragging: boolean } | undefined;
  const at = (event: MouseEvent) => {
    const box = element.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  };
  const listeners: Record<string, (event: never) => void> = {
    pointerdown(event: PointerEvent) {
      if (event.button === 0) down = { ...at(event), dragging: false };
    },
    pointermove(event: PointerEvent) {
      const now = at(event);
      if (down && event.buttons & 1) {
        const dx = now.x - down.x;
        const dy = now.y - down.y;
        if (down.dragging || Math.abs(dx) + Math.abs(dy) > DRAG) {
          down = { ...now, dragging: true };
          events.dragged(dx, dy);
          return;
        }
      }
      events.moved(now.x, now.y);
    },
    pointerup(event: PointerEvent) {
      const was = down;
      down = undefined;
      if (event.button === BACK) events.out();
      else if (event.button === 0 && was && !was.dragging) events.clicked(at(event).x, at(event).y);
    },
    pointerleave() {
      down = undefined;
      events.left();
    },
    contextmenu(event: MouseEvent) {
      event.preventDefault();
      events.out();
    },
    mousedown(event: MouseEvent) {
      // the Back button of a mouse leaves the page in a browser
      if (event.button === BACK || event.button === RIGHT) event.preventDefault();
    },
    wheel(event: WheelEvent) {
      event.preventDefault();
      const lines = event.deltaMode === 1 ? 16 : 1;
      const step = Math.max(-200, Math.min(200, event.deltaY * lines));
      const point = at(event);
      events.wheeled(Math.exp(-step * (event.ctrlKey ? 0.01 : 0.0022)), point.x, point.y);
    },
  };
  for (const [type, listener] of Object.entries(listeners))
    element.addEventListener(type, listener as EventListener, { passive: false });
  return () => {
    for (const [type, listener] of Object.entries(listeners))
      element.removeEventListener(type, listener as EventListener);
  };
}

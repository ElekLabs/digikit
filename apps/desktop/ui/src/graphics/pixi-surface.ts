// One Pixi canvas in one element: its start and end, its size, the theme, the loss of the graphics context, and
// one paint per frame however often it is asked for.
import { Application } from 'pixi.js';
import 'pixi.js/unsafe-eval';
import { errorText } from '@digi/error-text';
import { watchTheme } from './theme-watch';

export interface PixiPainter {
  /** Once, when the canvas is there. */
  start(app: Application): void;
  /** The colours changed: what was drawn with them is drawn again at the next paint. */
  themed(): void;
  /** Draws; true asks for the next frame. */
  paint(app: Application, width: number, height: number, now: number): boolean;
  /** Why nothing is drawn; '' when it is drawn again. */
  failed(message: string): void;
}

export interface PixiSurface {
  canvas(): HTMLCanvasElement | undefined;
  /** Paints at the next frame. */
  request(): void;
  destroy(): void;
}

export function openPixiSurface(element: HTMLElement, painter: PixiPainter): PixiSurface {
  let app: Application | undefined;
  let frame = 0;
  let lost = false;
  let ended = false;
  let release = () => {};

  const draw = (now: number) => {
    frame = 0;
    const { clientWidth: width, clientHeight: height } = element;
    if (!app || !width || !height) return;
    try {
      if (app.screen.width !== width || app.screen.height !== height) app.renderer.resize(width, height);
      const again = painter.paint(app, width, height, now);
      app.render();
      painter.failed('');
      if (again) request();
    } catch (error) {
      painter.failed(errorText(error));
    }
  };
  function request() {
    if (!frame && !lost && !ended && app) frame = requestAnimationFrame(draw);
  }

  async function start() {
    const made = new Application();
    try {
      await made.init({
        preference: 'webgl',
        backgroundAlpha: 0,
        antialias: false,
        autoStart: false,
        autoDensity: true,
        resolution: Math.min(2, window.devicePixelRatio),
      });
    } catch (error) {
      if (!ended) painter.failed(errorText(error));
      return;
    }
    const destroy = () => made.destroy({ removeView: true }, { children: true });
    if (ended) return destroy();
    app = made;
    const canvas = made.canvas;
    element.append(canvas);
    const onLost = (event: Event) => {
      event.preventDefault();
      lost = true;
      cancelAnimationFrame(frame);
      frame = 0;
      painter.failed('Graphics context lost');
    };
    const onRestored = () => {
      lost = false;
      request();
    };
    canvas.addEventListener('webglcontextlost', onLost);
    canvas.addEventListener('webglcontextrestored', onRestored);
    const resize = new ResizeObserver(() => request());
    resize.observe(element);
    const unwatch = watchTheme(() => {
      painter.themed();
      request();
    });
    release = () => {
      unwatch();
      resize.disconnect();
      cancelAnimationFrame(frame);
      canvas.removeEventListener('webglcontextlost', onLost);
      canvas.removeEventListener('webglcontextrestored', onRestored);
      destroy();
    };
    painter.start(made);
    request();
  }
  void start();

  return {
    canvas: () => app?.canvas,
    request,
    destroy() {
      if (ended) return;
      ended = true;
      release();
    },
  };
}

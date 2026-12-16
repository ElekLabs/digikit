import type { DkSession, FirmwareView, RuntimeEvent } from '@digi/dk-session';
import type { Until } from './ui.ts';

/** An armed view observer (`withViewObserver`): the generation of its VIEW_CHANGED events and the top view now. */
export interface ViewWatch {
  readonly generation: number;
  current(): Promise<FirmwareView>;
}

/** The watch of an armed observer of generation `generation`. */
export function viewWatch(dk: Pick<DkSession, 'viewObserver'>, generation: number): ViewWatch {
  return {
    generation,
    async current() {
      const snapshot = (await dk.viewObserver())?.snapshot;
      if (!snapshot) throw new Error('the view observer has no snapshot');
      return snapshot;
    },
  };
}

/** VIEW_CHANGED of this watch's generation whose arguments (old view, view, old class, class) satisfy `match`. */
export function viewChanged(
  watch: Pick<ViewWatch, 'generation'>,
  match: (a: { oldView: number; view: number; oldClass: number; classId: number }) => boolean = () => true,
  withinMs = 5000,
): Until {
  return {
    event: 'VIEW_CHANGED',
    withinMs,
    match: (e: RuntimeEvent) => {
      const [oldView, view, oldClass, classId, generation] = e.args as [number, number, number, number, number];
      return generation === watch.generation && match({ oldView, view, oldClass, classId });
    },
  };
}

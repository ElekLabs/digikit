// What the map's panel asks of the thing that draws the map, so that a test can stand in for it.
import type { Size } from './layout-tiles';
import type { MapTarget } from './map-focus';
import type { MapScene } from './map-scene';

export interface MapViewEvents {
  resized(size: Size): void;
  picked(target: MapTarget): void;
  /** A right click or the mouse's Back button. */
  out(): void;
  /** What the pointer is on, at a point of the surface; nothing when it left. */
  hovered(at?: { target: MapTarget; x: number; y: number }): void;
  /** Why nothing is drawn; '' when it is drawn again. */
  failed(message: string): void;
}

export interface CodeMapView {
  /** Nothing: there is no map to draw or to click. */
  show(scene: MapScene | undefined): void;
  /** Zooms about the middle; 0 goes back to the whole picture. */
  zoom(factor: number): void;
  destroy(): void;
}

export type CreateCodeMapView = (surface: HTMLElement, events: MapViewEvents) => CodeMapView;

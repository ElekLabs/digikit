// Zoom and pan over a picture that is fitted into a surface. A point of the surface is `world * scale + offset`.
import type { Size } from './layout-tiles';

export interface Camera {
  zoom: number;
  x: number;
  y: number;
}

export const HOME: Camera = { zoom: 1, x: 0, y: 0 };
const MAX_ZOOM = 40;

export interface Projection {
  sx: number;
  sy: number;
  x: number;
  y: number;
}

/** From the picture to the surface. */
export function projection(camera: Camera, picture: Size, surface: Size): Projection {
  return {
    sx: (surface.width / (picture.width || 1)) * camera.zoom,
    sy: (surface.height / (picture.height || 1)) * camera.zoom,
    x: camera.x,
    y: camera.y,
  };
}

export const toPicture = (map: Projection, x: number, y: number) => ({
  x: (x - map.x) / map.sx,
  y: (y - map.y) / map.sy,
});

/** The picture never leaves a part of the surface empty. */
function clamp(camera: Camera, surface: Size): Camera {
  const least = (length: number) => length * (1 - camera.zoom);
  return {
    zoom: camera.zoom,
    x: Math.min(0, Math.max(least(surface.width), camera.x)),
    y: Math.min(0, Math.max(least(surface.height), camera.y)),
  };
}

/** The point of the surface stays where it is. */
export function zoomAt(camera: Camera, factor: number, x: number, y: number, surface: Size): Camera {
  const zoom = Math.min(MAX_ZOOM, Math.max(1, camera.zoom * factor));
  const by = zoom / camera.zoom;
  return clamp({ zoom, x: x - (x - camera.x) * by, y: y - (y - camera.y) * by }, surface);
}

export const panBy = (camera: Camera, dx: number, dy: number, surface: Size): Camera =>
  clamp({ zoom: camera.zoom, x: camera.x + dx, y: camera.y + dy }, surface);

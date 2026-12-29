// Draws a scene with Pixi: one particle per tile, so that a zoom or a pan moves what is drawn and builds
// nothing. It decides nothing: what is where and how it looks comes with the scene.
import {
  BitmapText,
  Color,
  Container,
  Graphics,
  Particle,
  ParticleContainer,
  Texture,
  type Application,
} from 'pixi.js';
import { openPixiSurface } from '../../graphics/pixi-surface';
import { revealAt, unmeasured, type Light } from './highlight';
import { GLIDE_MS, between, eased, startsOf } from './glide';
import { HOME, panBy, projection, toPicture, zoomAt, type Camera, type Projection } from './map-camera';
import { labelsFor } from './map-labels';
import { hitAt, type Picture, type Rect, type Size } from './layout-tiles';
import { unmeasuredPlaces, type MapScene } from './map-scene';
import type { CodeMapView, MapViewEvents } from './map-view';
import { listenPointer } from './pointer';

/** The theme's colours by role; green works it out, violet its sound changes. */
const TOKENS = {
  ground: '--panel',
  block: '--panel-2',
  named: '--line-2',
  plain: '--panel-3',
  ink: '--ink',
  soft: '--ink-2',
  faint: '--ink-3',
  state: '--ok',
  signal: '--file-data',
  ran: '--amber',
  caller: '--ink',
  callee: '--teal',
  cursor: '--action',
} as const;

type Palette = Record<keyof typeof TOKENS, number>;

function paletteOf(element: HTMLElement): Palette {
  const styles = getComputedStyle(element);
  const read = (token: string) => {
    const value = styles.getPropertyValue(token).trim() || '#808080';
    try {
      return new Color(value).toNumber();
    } catch {
      return 0x808080;
    }
  };
  return Object.fromEntries(Object.entries(TOKENS).map(([role, token]) => [role, read(token)])) as Palette;
}

const DIM = 0.22;
const UNMEASURED = 0.5;
const FADE_MS = 220;
const PULSE_MS = 700;

const onSurface = (rect: Rect, map: Projection): Rect => ({
  x: rect.x * map.sx + map.x,
  y: rect.y * map.sy + map.y,
  w: rect.w * map.sx,
  h: rect.h * map.sy,
});

const near = (now: number, then: number) => now > then * 0.8 && now < then * 1.25;

/** Diagonal lines over the rectangle: a second sign beside the colour. */
function hatch(into: Graphics, { x, y, w, h }: Rect): void {
  for (let at = 6; at < w + h; at += 6) {
    into.moveTo(x + Math.min(at, w), y + Math.max(0, at - w)).lineTo(x + Math.max(0, at - h), y + Math.min(at, h));
  }
}

/** The hatch over what of the rectangle is on the surface: a zoomed-in one is far larger than that. */
function hatchWithin(into: Graphics, rect: Rect, surface: Size): void {
  const x = Math.max(0, rect.x);
  const y = Math.max(0, rect.y);
  const w = Math.min(surface.width, rect.x + rect.w) - x;
  const h = Math.min(surface.height, rect.y + rect.h) - y;
  if (w > 0 && h > 0) hatch(into, { x, y, w, h });
}

export function createCodeMapView(element: HTMLElement, events: MapViewEvents): CodeMapView {
  let scene: MapScene | undefined;
  let camera: Camera = HOME;
  let size: Size = { width: element.clientWidth, height: element.clientHeight };
  /** The tiles' places when the glide started, and when. */
  let starts: Rect[] = [];
  let glideAt = 0;
  let revealFrom = 0;
  let shownPicture: Picture | undefined;
  let tilesStale = true;
  let framesStale = true;
  let labelsStale = true;
  /** The scale that the tiles' gaps were made for. */
  let built = { sx: 1, sy: 1 };
  let wordsAt = '';

  const frames = new Graphics();
  const tiles = new ParticleContainer({
    texture: Texture.WHITE,
    // nothing is uploaded again unless `update` says so: a zoom or a pan then costs what moving one thing does
    dynamicProperties: { position: false, vertex: false, color: false, rotation: false, uvs: false },
  });
  const world = new Container();
  const marks = new Graphics();
  const words = new Container();
  const pool: BitmapText[] = [];
  let particles: Particle[] = [];
  world.addChild(frames, tiles);

  const now = () => performance.now();
  /** The theme's colours, read once for each theme. */
  let theme: Palette | undefined;
  /** While the tiles are on their way, what is under the pointer is not what is seen there. */
  const settling = () => !!scene?.motion && now() - glideAt < GLIDE_MS;
  const surface = openPixiSurface(element, {
    start: (app: Application) => app.stage.addChild(world, marks, words),
    themed: () => {
      theme = undefined;
      tilesStale = framesStale = labelsStale = true;
    },
    paint,
    failed: (message) => events.failed(message),
  });

  function paint(_app: Application, width: number, height: number, time: number): boolean {
    if (width !== size.width || height !== size.height) {
      size = { width, height };
      tilesStale = labelsStale = true;
      events.resized(size);
    }
    world.visible = marks.visible = words.visible = !!scene;
    if (!scene) return false;
    const { picture, motion } = scene;
    const map = projection(camera, picture, size);
    world.position.set(map.x, map.y);
    world.scale.set(map.sx, map.sy);
    theme ??= paletteOf(element);
    const colors = theme;

    const gliding = motion && time - glideAt < GLIDE_MS;
    const part = gliding ? eased((time - glideAt) / GLIDE_MS) : 1;
    const lights = scene.highlight?.lights;
    // only lights with a place in an order come on one after another
    const inOrder = [...(lights?.values() ?? [])].filter((light) => light.order !== undefined).length;
    const since = motion ? time - revealFrom : Infinity;
    const revealing = inOrder > 0 && since < revealAt(inOrder, inOrder) + FADE_MS + PULSE_MS;

    // a zoom moves the tiles that are there; they are made again only when the gaps would show
    if (tilesStale || gliding || revealing || !near(map.sx, built.sx) || !near(map.sy, built.sy)) {
      drawTiles(picture, map, colors, part, since);
      // after a glide or a reveal, one more time at its end
      tilesStale = gliding || revealing;
      built = map;
    }
    if (framesStale) {
      drawFrames(picture, colors);
      framesStale = false;
    }
    frames.alpha = part;
    drawMarks(map, colors, since, gliding);
    words.visible = !gliding;
    if (!gliding) {
      // placed anew only when something moved them
      const key = `${map.sx} ${map.sy} ${map.x} ${map.y}`;
      if (labelsStale || revealing || key !== wordsAt) {
        drawLabels(picture, map, colors, since);
        wordsAt = key;
        labelsStale = revealing;
      }
    }
    return gliding || revealing;
  }

  /** How far the light of a function is on, from 0 to 1. */
  function revealed({ order }: Light, lights: number, since: number): number {
    return order === undefined ? 1 : Math.min(1, Math.max(0, (since - revealAt(order, lights)) / FADE_MS));
  }

  function drawTiles(picture: Picture, map: Projection, palette: Palette, part: number, since: number): void {
    const lights = scene!.highlight?.lights;
    if (particles.length !== picture.tiles.length) {
      tiles.removeParticles();
      particles = picture.tiles.map(() => new Particle({ texture: Texture.WHITE }));
      if (particles.length) tiles.addParticle(...particles);
    }
    // one surface point between tiles, whatever the zoom
    const gapX = 1 / map.sx;
    const gapY = 1 / map.sy;
    for (let at = 0; at < picture.tiles.length; at++) {
      const tile = picture.tiles[at]!;
      const rect = part < 1 ? between(starts[at]!, tile, part) : tile;
      const particle = particles[at]!;
      particle.x = rect.x + Math.min(gapX, rect.w / 4) / 2;
      particle.y = rect.y + Math.min(gapY, rect.h / 4) / 2;
      particle.scaleX = Math.max(rect.w - Math.min(gapX, rect.w / 4), 0);
      particle.scaleY = Math.max(rect.h - Math.min(gapY, rect.h / 4), 0);
      const light = lights?.get(tile.key);
      const on = light ? revealed(light, lights!.size, since) : 0;
      const dim = scene!.dim(tile.of);
      particle.tint = on > 0 ? palette[light!.kind] : tile.of.named ? palette.named : palette.plain;
      // of a processor nothing is said about, a tile is fainter and its place is hatched
      const unsaid = unmeasured(scene!.highlight, tile.of.cpu);
      particle.alpha = (dim ? DIM : unsaid ? UNMEASURED : 1) * (on > 0 ? 0.35 + 0.65 * on * (light!.strength ?? 1) : 1);
    }
    tiles.update();
  }

  function drawFrames(picture: Picture, palette: Palette): void {
    frames.clear();
    for (const frame of picture.frames) {
      if (frame.target.kind !== 'block') continue;
      frames.rect(frame.x + 0.5, frame.y + 0.5, Math.max(0, frame.w - 1), Math.max(0, frame.h - 1));
    }
    frames.fill(palette.block);
  }

  function drawMarks(map: Projection, palette: Palette, since: number, gliding: boolean): void {
    marks.clear();
    if (gliding) return;
    const { picture, highlight, selected, cursor, links } = scene!;
    const lights = highlight?.lights;
    const unsaid = unmeasuredPlaces(picture, highlight);
    for (const place of unsaid) hatchWithin(marks, onSurface(place, map), size);
    if (unsaid.length) marks.stroke({ color: palette.faint, width: 1, alpha: 0.35 });
    if (lights?.size) {
      for (const tile of picture.tiles) {
        const light = lights.get(tile.key);
        if (!light || scene!.dim(tile.of)) continue;
        const on = revealed(light, lights.size, since);
        const rect = onSurface(tile, map);
        if (!on || rect.w < 5 || rect.h < 5) continue;
        if (light.kind === 'state') {
          // a ring inside: works it out
          marks.rect(rect.x + 2, rect.y + 2, rect.w - 4, rect.h - 4).stroke({ color: palette.ink, width: 2 });
        } else if (light.kind === 'signal') {
          hatch(marks, rect);
          marks.stroke({ color: palette.ground, width: 1, alpha: 0.5 });
        }
        const age = light.order === undefined ? -1 : since - revealAt(light.order, lights.size) - FADE_MS;
        if (age >= 0 && age < PULSE_MS) {
          const grow = 2 + (age / PULSE_MS) * 8;
          marks
            .rect(rect.x - grow, rect.y - grow, rect.w + 2 * grow, rect.h + 2 * grow)
            .stroke({ color: palette[light.kind], width: 2, alpha: 1 - age / PULSE_MS });
        }
      }
    }
    for (const link of links) {
      const from = onSurface(link.from, map);
      const to = onSurface(link.to, map);
      const color = palette[link.kind];
      const [ax, ay, bx, by] = [from.x + from.w / 2, from.y + from.h / 2, to.x + to.w / 2, to.y + to.h / 2];
      // over a rim of the ground, so that it reads on a lit tile too
      for (const [stroke, width] of [
        [palette.ground, 4],
        [color, 1.5],
      ] as const) {
        marks.moveTo(ax, ay).quadraticCurveTo((ax + bx) / 2, (ay + by) / 2 - Math.abs(ax - bx) * 0.18, bx, by);
        marks.stroke({ color: stroke, width });
      }
      // the dot is at the called end: the direction without the colour
      marks.circle(bx, by, 3.5).fill(color);
      const other = link.kind === 'caller' ? from : to;
      marks.rect(other.x, other.y, other.w, other.h).stroke({ color, width: 1.5 });
    }
    if (selected) {
      const rect = onSurface(selected, map);
      marks.rect(rect.x, rect.y, rect.w, rect.h).stroke({ color: palette.ink, width: 3 });
    }
    if (cursor) {
      const rect = onSurface(cursor, map);
      marks.rect(rect.x - 1, rect.y - 1, rect.w + 2, rect.h + 2).stroke({ color: palette.ground, width: 4 });
      marks.rect(rect.x - 1, rect.y - 1, rect.w + 2, rect.h + 2).stroke({ color: palette.cursor, width: 2 });
    }
  }

  function drawLabels(picture: Picture, map: Projection, palette: Palette, since: number): void {
    const lights = scene!.highlight?.lights;
    const inBlock = picture.frames.length === 1 && picture.frames[0]!.target.kind === 'block';
    const labels = labelsFor(picture, map, size, inBlock || camera.zoom > 3);
    for (let at = 0; at < labels.length; at++) {
      const label = labels[at]!;
      let text = pool[at];
      if (!text) {
        text = new BitmapText({ text: '', style: { fontFamily: 'JetBrains Mono', fontSize: 10, fill: 0xffffff } });
        pool.push(text);
        words.addChild(text);
      }
      const tile = label.tile === undefined ? undefined : picture.tiles[label.tile];
      const light = tile && lights?.get(tile.key);
      const on = light ? revealed(light, lights!.size, since) > 0.5 : false;
      text.text = label.text;
      text.position.set(label.x, label.y);
      text.tint = on
        ? palette.ground
        : label.kind === 'processor' || tile?.of.named
          ? palette.ink
          : label.kind === 'block'
            ? palette.soft
            : palette.faint;
      text.alpha = tile && scene!.dim(tile.of) ? DIM : 1;
      text.visible = true;
    }
    for (let at = labels.length; at < pool.length; at++) pool[at]!.visible = false;
  }

  const look = (next: Camera) => {
    camera = next;
    surface.request();
  };
  const hit = (x: number, y: number) => {
    if (!scene || settling()) return;
    const point = toPicture(projection(camera, scene.picture, size), x, y);
    return hitAt(scene.picture, point.x, point.y);
  };
  const unlisten = listenPointer(element, {
    moved: (x, y) => {
      const found = hit(x, y);
      element.style.cursor = found ? 'pointer' : 'default';
      events.hovered(found && { target: found.target, x, y });
    },
    left: () => events.hovered(),
    clicked: (x, y) => {
      const found = hit(x, y);
      if (found) events.picked(found.target);
    },
    dragged: (dx, dy) => look(panBy(camera, dx, dy, size)),
    wheeled: (factor, x, y) => look(zoomAt(camera, factor, x, y, size)),
    out: () => events.out(),
  });
  const observer = new ResizeObserver(() => {
    events.resized({ width: element.clientWidth, height: element.clientHeight });
    surface.request();
  });
  observer.observe(element);
  events.resized(size);

  return {
    show(next) {
      if (!next) {
        scene = shownPicture = undefined;
        element.style.cursor = 'default';
        surface.request();
        return;
      }
      const picture = next.picture;
      if (picture !== shownPicture) {
        starts = startsOf(shownPicture, picture);
        glideAt = shownPicture ? now() : -Infinity;
        shownPicture = picture;
        camera = HOME;
        framesStale = true;
      }
      if (next.replay !== scene?.replay || next.highlight !== scene.highlight) revealFrom = now();
      scene = next;
      tilesStale = labelsStale = true;
      surface.request();
    },
    zoom(factor) {
      look(factor ? zoomAt(camera, factor, size.width / 2, size.height / 2, size) : HOME);
    },
    destroy() {
      observer.disconnect();
      unlisten();
      surface.destroy();
    },
  };
}

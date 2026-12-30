import { readFileSync } from 'node:fs';
import { parse } from 'smol-toml';
import { describe, expect, it } from 'vitest';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import {
  defaultFaceplate,
  faceplateIds,
  panelOf,
  panels,
  runtimeFaceplateIds,
} from '@digi/workbench-core/data/faceplates.ts';

describe('faceplate choice', () => {
  it('offers only devices with a runtime, and each has a faceplate', () => {
    expect(runtimeFaceplateIds.length).toBeGreaterThan(0);
    for (const id of runtimeFaceplateIds) {
      expect(registry.runtimeIds).toContain(id);
      expect(Object.hasOwn(panels, id)).toBe(true);
    }
    for (const id of faceplateIds) expect(runtimeFaceplateIds.includes(id)).toBe(registry.runtimeIds.includes(id));
  });
  it('starts on a runtime device with a faceplate', () => {
    expect(runtimeFaceplateIds).toContain(defaultFaceplate);
  });
  it('panelOf gives the faceplate of a device and names one that has none', () => {
    expect(panelOf(defaultFaceplate)).toBe(panels[defaultFaceplate]);
    expect(() => panelOf('nonesuch')).toThrow("no faceplate for device 'nonesuch'");
    expect(() => panelOf('toString')).toThrow("no faceplate for device 'toString'");
  });
  it('does not take inherited object keys as devices', () => {
    expect(Object.hasOwn(panels, 'toString')).toBe(false);
    expect(Object.hasOwn(panels, 'constructor')).toBe(false);
  });
});

describe('faceplate keys follow the device key table', () => {
  it('draws FUNC on the key the device data names FUNC, which is the key that latches', () => {
    for (const [id, panel] of Object.entries(panels)) {
      const func = registry.get(id).panelKeys.code('FUNC');
      expect(panel.func, id).toBe(func);
      expect(panel.keys.find((k) => k.legend === 'FUNC')?.code, id).toBe(func);
    }
  });
  it('prints on a key what the device file declares for it', () => {
    for (const [id, panel] of Object.entries(panels)) {
      const file = new URL(`../../../../devices/${registry.get(id).stem}.toml`, import.meta.url);
      const device = parse(readFileSync(file, 'utf8')) as { input?: { key_labels?: Record<string, string> } };
      for (const [name, label] of Object.entries(device.input?.key_labels ?? {})) {
        const code = registry.get(id).panelKeys.code(name);
        expect(panel.keys.find((k) => k.code === code)?.legend, `${id} ${name}`).toBe(label);
      }
    }
  });
  it('draws every key of the table once, key or encoder push, and no code the table lacks', () => {
    for (const [id, panel] of Object.entries(panels)) {
      const drawn = [
        ...panel.keys.map((k) => k.code),
        ...panel.knobs.flatMap((k) => (k.push === undefined ? [] : [k.push])),
      ];
      const table = registry.get(id).panelKeys.keys.map((k) => k.code);
      expect(
        [...drawn].toSorted((a, b) => a - b),
        id,
      ).toEqual([...table].toSorted((a, b) => a - b));
    }
  });
});

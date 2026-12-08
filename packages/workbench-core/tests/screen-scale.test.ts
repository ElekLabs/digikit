// fitIntegerScale (packages/workbench-core/ui/screen/screen-scale.ts): whole-pixel scale of a screen in an area.
import { expect, it } from 'vitest';
import { fitIntegerScale } from '../ui/screen/screen-scale.ts';

const oled = { width: 128, height: 64 };

it('takes the largest whole scale that fits both ways', () => {
  expect(fitIntegerScale({ width: 1000, height: 1000 }, oled)).toBe(7);
  expect(fitIntegerScale({ width: 1000, height: 300 }, oled)).toBe(4);
  expect(fitIntegerScale({ width: 256, height: 128 }, oled)).toBe(2);
  expect(fitIntegerScale({ width: 255, height: 128 }, oled)).toBe(1);
});

it('falls back to the fractional fit when even 1x overflows', () => {
  expect(fitIntegerScale({ width: 64, height: 100 }, oled)).toBe(0.5);
  expect(fitIntegerScale({ width: 200, height: 16 }, oled)).toBe(0.25);
});

it('an empty area gives no scale', () => {
  expect(fitIntegerScale({ width: 0, height: 100 }, oled)).toBe(0);
});

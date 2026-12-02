// What a device test source pins: the devices it names (`devices: ['<dev>']`, `describeOn('<dev>'`, `<dev>Tests(`) and whether the pin is
// partial, i.e. some top-level suite of the file is not pinned (or it pins through `describeOn(<identifier>.`). A top-level suite is an
// opener at the start of a line (`cardRigs(`, `runtimeRig(`, `describe(`, `describeOn(`); its pin sits before its callback (`=>`).
// Suites nested in a pinned suite inherit its pin and are not counted.
const OPENER = /^(?:cardRigs?|runtimeRigs?|describe|describeOn)\(/gm;

export const pinned = (source, devices) => {
  const pins = new Set();
  const names = devices.join('|');
  const pin = `devices: \\['(${names})'\\]|describeOn\\('(${names})'`;
  for (const m of source.matchAll(new RegExp(pin, 'g'))) pins.add(m[1] ?? m[2]);
  // the SHOT files of a device run through a helper that pins it (`<device>Tests(`): a whole-file pin
  let helper = false;
  for (const d of devices)
    if (new RegExp(`\\b${d}Tests\\(`).test(source)) {
      pins.add(d);
      helper = true;
    }
  const unpinnedSuite = [...source.matchAll(OPENER)].some((m) => {
    const callback = source.indexOf('=>', m.index);
    return !new RegExp(pin).test(source.slice(m.index, callback === -1 ? undefined : callback));
  });
  const partial = /describeOn\(\s*\w+\./.test(source) || (!helper && pins.size > 0 && unpinnedSuite);
  return { pins, partial };
};

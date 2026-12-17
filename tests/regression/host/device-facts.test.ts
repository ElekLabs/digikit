import { describe, expect, test } from 'vitest';
import { bootWindowFacts, deviceFile } from '@digi/test-support';
import { deviceProfile, portAnchorAddress } from '../runtime/device-data.ts';
import { FIRMWARE, selectDevices } from '../runtime/devices.ts';

// Device facts in devices/*.toml that name firmware addresses must agree with the resolved port of the image the tests run on.
// The struct offsets of the view stack and of the ConfirmWindow (`view_manager_off`, `list_off`, `list_prev_off`, `node_view_off`, `confirm_result_off`, `confirm_title_off`) stay facts of the file:
// the notes in devices/digitakt-ii.toml name the code that they were read from.
describe.each(selectDevices())('%s device facts against the port', (device) => {
  const anchor = (name: string) => portAnchorAddress(device, FIRMWARE[device], name);

  test('[ui] brain_ptr is the address of the cf.view.value.brain anchor', () => {
    expect(deviceProfile(device).ui.brain_ptr).toBe(anchor('cf.view.value.brain'));
  });

  test('every address of [ui.boot_window] is the address of its port anchor', () => {
    const facts = bootWindowFacts(device);
    if (!facts) return; // a device without a boot window has no such facts
    expect({
      main_vptr: facts.mainVptr,
      confirm_vptr: facts.confirmVptr,
      progress_vptr: facts.progressVptr,
      fs_mounted_ptr: facts.fsMountedPtr,
      fs_state_ptr: facts.fsStatePtr,
      fs_checked_ptr: facts.fsCheckedPtr,
    }).toEqual({
      main_vptr: anchor('cf.view.site.main_screen_vptr_lit'),
      confirm_vptr: anchor('cf.window.site.confirm_vptr_lit'),
      progress_vptr: anchor('cf.window.site.progress_vptr_lit'),
      fs_mounted_ptr: anchor('cf.storage.value.fs_mounted'),
      fs_state_ptr: anchor('cf.storage.value.fs_state'),
      fs_checked_ptr: anchor('cf.storage.value.fs_checked'),
    });
    expect(facts.brainPtr).toBe(anchor('cf.view.value.brain'));
  });
});

// A key that a shared test helper reads from `[ui]` or `[ui.views]` must exist in every device file, or the helper fails on a device run
// (the save helper read `current_slot_byte` that the Syntakt file lacked). The three files keep one key set; each exception names why.
describe('the [ui] key set of the device files', () => {
  const EXCEPT_VIEWS: Record<string, string> = {
    sound_menu: 'the Syntakt SOUND menu; the other devices have no such menu',
    vertical_menu: 'read by the ui-demo test, which runs on DT2 and DN2 only',
    message: 'read by the ui-demo test, which runs on DT2 and DN2 only',
    multi_choice: 'read by the ui-demo test, which runs on DT2 and DN2 only',
    machine_list: 'the Syntakt gives it in [ui.machine_list] (vptr), not in [ui.views]',
  };
  const keysOf = (device: 'dt2' | 'dn2' | 'st') => {
    const ui = deviceFile(device).file.ui ?? {};
    const scalars = Object.keys(ui).filter((k) => typeof ui[k] !== 'object');
    const views = Object.keys(ui.views ?? {}).filter((k) => !(k in EXCEPT_VIEWS));
    return { scalars: scalars.toSorted(), views: views.toSorted() };
  };

  test('current_slot_byte and the named views are the same on DT2, DN2 and Syntakt', () => {
    const dt2 = keysOf('dt2');
    expect(keysOf('dn2')).toEqual(dt2);
    expect(keysOf('st')).toEqual(dt2);
  });
});

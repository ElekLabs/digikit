import { conformanceSuite } from './load.ts';

// One file, both devices: the device run (`DIGI_DEVICE`) selects the suite that runs (`selectDevices`).
conformanceSuite('dn2');
conformanceSuite('dt2');

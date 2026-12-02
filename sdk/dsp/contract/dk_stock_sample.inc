// dk_stock_sample.inc: the stock sample slots for a machine that plays the track's stock sample slot (device-test build). Hand-written.
//
// core/dyndsp exports these three (dyndsp_info; runtime 0.13.7, a device-test addition):
//   _fw_frame         the frame copy: the knob halfwords of every track, as core/services/machines' dispatch reads them;
//   _fw_sample_slots  the stock DSP slot table (startL, startR, length in bytes per channel, rate, stereo byte);
//   _fw_sample_base   the stock pool base the slot starts are relative to.
// Read only. Include this file once per module.
#ifndef DK_STOCK_SAMPLE_INC
#define DK_STOCK_SAMPLE_INC
.EXTERN _fw_frame;
.EXTERN _fw_sample_slots;
.EXTERN _fw_sample_base;
#endif

/* PROBE, lane led-probe only, never merged: an LedHandler part and type information of our own on the module view (docs/findings, view LED claim). */
#ifndef DK_UI_PROBE_LED_CLAIM_H
#define DK_UI_PROBE_LED_CLAIM_H
#include <stdint.h>

/* The part behind the slot word: the LedHandler vptr, then the two words the firmware's LED walker writes (the LEDs the handler claimed). */
#define PROBE_LED_PART_BYTES 12u

/* Makes the part at `obj + part_at` of the module view `obj` and gives the view our type information. `view_vt` and `enc_vt` are our two copied
   vtables (from their offset_to_top word). Does nothing on a device whose addresses this probe does not know. */
void probe_led_claim_attach(uint8_t *obj, uint32_t part_at, uint32_t *view_vt, uint32_t *enc_vt);

#endif

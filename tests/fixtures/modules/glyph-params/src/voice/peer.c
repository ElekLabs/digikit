/* test/glyph-params, the peer voice: the machine contract in C for the ColdFire of a device without a SHARC DSP (the peer voice host, runtime/platform/peer-audio).
   It does nothing: `render` ends the voice at once. The SHARC voice (src/dsp/machine.s) is the other devices' voice of the same machine. The symbols are gmach_desc,
   gmach_note_on and gmach_render (the machine id `gmach`). Position-independent, one text and one data section, as test/sine's peer voice. */
#include <dk/machines/gen/machine.h>

#ifdef __m68k__
#define GM_TEXT __attribute__((section(".text.voice")))
#define GM_DATA __attribute__((section(".rodata.voice")))
#else
#define GM_TEXT
#define GM_DATA
#endif

GM_DATA const dk_machine_desc gmach_desc = {
    .magic = DK_MAGIC,
    .contract = DK_MACHINE_V1,
    .n_params = 0,
    .voices = 8,
    .state_bytes = 8,
    .state_clear_bytes = 8,
    .max_call_depth = 0,
    .stack_bytes = 64,
};

GM_TEXT int32_t gmach_note_on(void *state, const dk_voice_in *in, const int32_t *params)
{
    (void)state;
    (void)in;
    (void)params;
    return 0;
}

GM_TEXT int32_t gmach_render(void *state, const dk_voice_in *in, const int32_t *params)
{
    (void)state;
    (void)in;
    (void)params;
    return DK_DONE;
}

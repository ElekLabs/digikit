/* The stand-in of the `workbench_descriptor.h` patchkit generates, for the host test of the module's lifecycle: the same names, over the fake settings of lifecycle-driver.c (a lane's values are
 * plain numbers there). The byte encoding of a setting is the generator's and has its own checks; what this test needs is that the module reads the lanes as a lane. */
#ifndef WORKBENCH_DESCRIPTOR_H
#define WORKBENCH_DESCRIPTOR_H
#include <stdint.h>

#include <dk/platform/settings.h>

#define WB_SETTING_GEN1_COUNT 2
#define WB_SETTING_GEN2_COUNT 2
#define WB_SETTING_GEN3_COUNT 2

static const uint8_t dk_workbench_descriptor[1] = {0};

struct dk_settings {
    int32_t steps;
    int32_t track[3];
    uint8_t gen[3];
    int32_t dens[3];
    int32_t var[3];
};

static inline int32_t wb_setting_steps_get(dk_settings *s)
{
    return s->steps;
}
static inline int32_t wb_setting_track1_get(dk_settings *s)
{
    return s->track[0];
}
static inline int32_t wb_setting_track2_get(dk_settings *s)
{
    return s->track[1];
}
static inline int32_t wb_setting_track3_get(dk_settings *s)
{
    return s->track[2];
}
static inline uint8_t wb_setting_gen1_get(dk_settings *s)
{
    return s->gen[0];
}
static inline uint8_t wb_setting_gen2_get(dk_settings *s)
{
    return s->gen[1];
}
static inline uint8_t wb_setting_gen3_get(dk_settings *s)
{
    return s->gen[2];
}
static inline int32_t wb_setting_dens1_get(dk_settings *s)
{
    return s->dens[0];
}
static inline int32_t wb_setting_dens2_get(dk_settings *s)
{
    return s->dens[1];
}
static inline int32_t wb_setting_dens3_get(dk_settings *s)
{
    return s->dens[2];
}
static inline int32_t wb_setting_var1_get(dk_settings *s)
{
    return s->var[0];
}
static inline int32_t wb_setting_var2_get(dk_settings *s)
{
    return s->var[1];
}
static inline int32_t wb_setting_var3_get(dk_settings *s)
{
    return s->var[2];
}

#endif

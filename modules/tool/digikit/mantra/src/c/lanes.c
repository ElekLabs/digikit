/* lanes: see lanes.h. */
#include "lanes.h"

#include "workbench_descriptor.h"

static dk_settings *settings;

typedef int32_t (*integer_get_fn)(dk_settings *s);
typedef uint8_t (*choice_get_fn)(dk_settings *s);

static const integer_get_fn track_of[LANES] = {wb_setting_track1_get, wb_setting_track2_get,
                                               wb_setting_track3_get};
static const choice_get_fn generator_of[LANES] = {wb_setting_gen1_get, wb_setting_gen2_get,
                                                  wb_setting_gen3_get};
static const integer_get_fn density_of[LANES] = {wb_setting_dens1_get, wb_setting_dens2_get,
                                                 wb_setting_dens3_get};
static const integer_get_fn variant_of[LANES] = {wb_setting_var1_get, wb_setting_var2_get,
                                                 wb_setting_var3_get};

void lanes_init(dk_settings *s)
{
    settings = s;
}

uint32_t lanes_length(void)
{
    return (uint32_t)wb_setting_steps_get(settings);
}

lane lanes_read(uint32_t index, uint32_t tracks)
{
    lane l = {LANE_OFF, 0, {0, 0}};
    if (index >= LANES)
        return l;
    /* the setting counts tracks from 1; 0 is off */
    uint32_t track = (uint32_t)track_of[index](settings);
    if (track >= 1 && track <= tracks)
        l.track = track - 1;
    l.generator = generator_of[index](settings);
    l.params.density = (uint32_t)density_of[index](settings);
    l.params.variant = (uint32_t)variant_of[index](settings);
    return l;
}

int lanes_for_track(uint32_t track, uint32_t tracks, lane *out)
{
    for (uint32_t i = 0; i < LANES; ++i) {
        lane l = lanes_read(i, tracks);
        if (l.track == track) {
            *out = l;
            return 1;
        }
    }
    return 0;
}

uint32_t lanes_tracks(uint32_t tracks)
{
    uint32_t set = 0;
    for (uint32_t i = 0; i < LANES; ++i) {
        lane l = lanes_read(i, tracks);
        if (l.track != LANE_OFF)
            set |= 1u << l.track;
    }
    return set;
}

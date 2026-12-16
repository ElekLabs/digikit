/* lanes: the settings of digikit/mantra, read as lanes. A lane is one track with one generator and its parameters; the module has a fixed set of them (workbench.toml). The owner of
 * the reading: nothing else touches a setting key. The values are read each time, so a change made in the Workbench or by hand is seen at the next pass. */
#ifndef LANES_H
#define LANES_H
#include <dk/core/module.h>
#include <dk/platform/settings.h>

#define LANES 3u
#define LANE_OFF 0xffffffffu

/* What a lane's settings give its generator: the density and what varies besides (the offset of spiral, the map of gravity), the first two values of the generator's parameters. */
typedef struct lane_params {
    uint32_t density;
    uint32_t variant;
} lane_params;

typedef struct lane {
    /* The 0-based track the lane drives, LANE_OFF for none. */
    uint32_t track;
    uint32_t generator;
    lane_params params;
} lane;

/* Read the settings through `settings`. */
void lanes_init(dk_settings *settings);

/* Lane `index` (below LANES) as the settings hold it now. A track at or above `tracks` is LANE_OFF. */
lane lanes_read(uint32_t index, uint32_t tracks);

/* The first lane that drives `track` among the lanes of `tracks` tracks: 1 and the lane in `out`, or 0 for none. */
int lanes_for_track(uint32_t track, uint32_t tracks, lane *out);

/* The tracks the lanes drive, bit t for track t. */
uint32_t lanes_tracks(uint32_t tracks);

#endif

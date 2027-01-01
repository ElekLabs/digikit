/* work: the one set of working lists of the module. Every call that needs a way back, a snapshot or a plan for the time of one call takes them from here. All
   run in the UI task, one at a time; nothing is kept in them between two calls of the module. */
#ifndef DK_SNAPSHOTS_WORK_H
#define DK_SNAPSHOTS_WORK_H
#include "../way_back/recall.h"

typedef struct snapshots_work {
    way_back now;
    knob_list snapshot;
    knob_list a, b; /* the two ends of MORPH */
    recall plan;
} snapshots_work;

extern snapshots_work work;

#endif

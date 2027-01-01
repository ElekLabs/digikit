/* snapshots: the owner of on and off. It carries out what recall decides: the way back of the live kit is kept before a knob is written, so that a project that is
   saved while a snapshot is on holds both, and a project that takes no write refuses the key before a knob moves. */
#ifndef DK_SNAPSHOTS_H
#define DK_SNAPSHOTS_H
#include "../store/snapshot_store.h"
#include "../way_back/recall.h"

enum snapshots_said {
    SNAPSHOTS_ON,
    SNAPSHOTS_OFF,
    SNAPSHOTS_EMPTY,
    SNAPSHOTS_BROKEN,
    SNAPSHOTS_REFUSED, /* `status` says why */
};

typedef struct snapshots_answer {
    enum snapshots_said said;
    uint8_t slot;
    uint8_t missing;
    int32_t status;
} snapshots_answer;

/* The key of snapshot `slot`, 1 to 16: on, or off when it is on in the live kit. */
snapshots_answer snapshots_press(const snapshots_calls *calls, uint8_t slot);
/* The way back of the kit first, `plan->next` and the knobs that go back; then the knobs of `plan`; then the way back without those that did. Each write says in
   `done` whether the knob took it. Every knob that the module writes goes
   through here, and the way back holds what it wrote. 0, or the status that refused it with nothing written. */
int32_t snapshots_carry_out(const snapshots_calls *calls, uint32_t kit, recall *plan);
/* Puts off what is on in the live kit, and puts back what an EDIT left there. 0 (also with nothing to do), or the status of a refusal. */
int32_t snapshots_off(const snapshots_calls *calls);
/* The off of snapshot `slot`, decided and not yet written: `*kit` is the live kit when the snapshot is on there, or MORPH with it as an end, with the plan in `work.plan` for
   snapshots_carry_out, else 0. 0, or why that is not known or why nothing may be written. So that who changes the saved place knows that the off will pass. */
int32_t snapshots_plan_off(const snapshots_calls *calls, uint8_t slot, uint32_t *kit);
/* The same for one knob that leaves what is on: when snapshot `slot` is on in the live kit, the knob goes back to the value from before, by the rule of the way
   back, and leaves it. A knob that is not there now stays in the way back and goes back later. */
int32_t snapshots_plan_let_go(const snapshots_calls *calls, uint8_t slot, dk_param_id id,
                              uint8_t track, uint32_t *kit);
/* What is on in the live kit and which EDIT broke off there, 0 for none. Only for a time with no EDIT. 0, or why that is not known. */
int32_t snapshots_look(const snapshots_calls *calls, uint8_t *on, uint8_t *broke);
/* Puts back what waits in the live kit while no snapshot is on. */
void snapshots_settle(const snapshots_calls *calls);

#endif

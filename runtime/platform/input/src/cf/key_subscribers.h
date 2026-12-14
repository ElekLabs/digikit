/* core/input: the key subscribers. Every key event of the panel passes the firmware's key walker once, in the UI task, before any view; the walker of this module (key-walk.s, entered by the
 * hook `cf.input.hook.key_event`, decided by key_walk.c) offers the event to every subscriber below in slot order. The slot table is key_subscribers.c; the info table
 * (`input_keys_info`) is keys_info.h.
 *
 * Context: key_subscribe and key_unsubscribe run in the UI task only (a service file subscribes in its start and unsubscribes in its stop, both in the UI task), and so does the walk
 * (the walker's hook passes to the stock walker when the interrupt mask is nonzero). One task reads and writes the slots, so the plain array needs no mask, lock or atomic: a walk
 * is never inside a subscriber when a subscribe or unsubscribe runs, and a subscriber that unsubscribes itself during the walk only empties its own slot. */
#ifndef KEY_SUBSCRIBERS_H
#define KEY_SUBSCRIBERS_H

#include <stdint.h>

/* A subscriber: `ev` is the firmware's KeyEvent (+0xc the key code, +0x10 the flags, bit 0 set on a press). Every subscriber is offered every event. A nonzero answer on a new down
   is a claim: the up and the repeats of that key then go to the subscriber alone and no view sees them. The answer for any other event is ignored. */
typedef uint32_t (*key_subscriber)(void *vc, const void *ev);

/* The slots of the table: the subscribers that can be set at once. It is the capacity of the platform table `key_subscribers` (`[limits] key_subscribers` of every device file, which
 * `tools/nx/key-slots.mjs` checks against this number): the descriptor of that table names `key_slots` as its one column. */
#define KEY_SUBSCRIBER_SLOTS 16u

#define KEYS_OK 0
#define KEYS_FULL (-1)      /* every slot holds a subscriber */
#define KEYS_DUPLICATE (-2) /* `fn` is subscribed already */
#define KEYS_NONE (-3)      /* `fn` is null, or (unsubscribe) not subscribed */

/* The slots, one subscriber each, null when free. Global only because it is the column of the platform table; key_subscribers.c and key_walk.c are its users. */
extern key_subscriber key_slots[KEY_SUBSCRIBER_SLOTS];

/* Puts `fn` in the first free slot. Returns the slot (0 .. KEY_SUBSCRIBER_SLOTS - 1), or KEYS_FULL, KEYS_DUPLICATE or KEYS_NONE with nothing changed. */
int32_t key_subscribe(key_subscriber fn);

/* Frees the slot of `fn`. Returns KEYS_OK, or KEYS_NONE when `fn` holds no slot. */
int32_t key_unsubscribe(key_subscriber fn);

#endif

/* yes_key: YES acts at its release, and only if no snapshot's key (YES + TRIG) came while it was held. All zero is up. */
#ifndef DK_SNAPSHOTS_YES_KEY_H
#define DK_SNAPSHOTS_YES_KEY_H

typedef struct yes_key {
    unsigned char down, used; /* used: a combination took this press */
} yes_key;

static inline void yes_key_press(yes_key *k)
{
    /* a repeat of a held YES is no new press */
    if (k->down)
        return;
    k->down = 1;
    k->used = 0;
}

/* A combination with YES came. */
static inline void yes_key_used(yes_key *k)
{
    k->used = 1;
}

/* 1 when the release is a YES of its own. */
static inline int yes_key_release(yes_key *k)
{
    const int alone = k->down && !k->used;
    k->down = 0;
    k->used = 0;
    return alone;
}

#endif

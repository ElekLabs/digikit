/* Host driver for the handlers of the Workbench queries (mapping_queries.c) over the fake service. LEARN's screen is the fake's start and stop. A failed check aborts. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include <dk/core/status.h>

#include "../src/c/learn_view.h"
#include "../src/c/mappings_view.h"
#include "fake.h"
#include "workbench_queries.h"

int32_t mappings_view_learn(void)
{
    return dk_midi_learn_start();
}

int32_t learn_view_stop(void)
{
    return dk_midi_learn_stop();
}

static mappings_ListReply list(uint32_t first)
{
    const mappings_ListRequest request = {first};
    mappings_ListReply reply;
    memset(&reply, 0, sizeof reply);
    assert(mappings_list(0, &request, &reply) == 0);
    return reply;
}

static mappings_WriteReply change(const mappings_Mapping *m, uint32_t to)
{
    mappings_ChangeRequest request = {0};
    mappings_WriteReply reply = {0};
    request.slot = m->slot;
    request.has_seen = 1;
    request.seen = m->record;
    request.number = 11;
    request.channel = 2;
    request.from = 5;
    request.to = to;
    assert(mappings_change(0, &request, &reply) == 0);
    return reply;
}

static mappings_WriteReply remove_mapping(const mappings_Mapping *m)
{
    mappings_DeleteRequest request = {0};
    mappings_WriteReply reply = {0};
    request.slot = m->slot;
    request.has_seen = 1;
    request.seen = m->record;
    assert(mappings_delete(0, &request, &reply) == 0);
    return reply;
}

static void the_list_comes_in_pages(void)
{
    midi_fake_sample();
    mappings_ListReply reply = list(0);
    assert(reply.mappings_count == 7 && reply.next == 7 && reply.revision == midi_fake.revision);
    const mappings_Mapping *m = &reply.mappings[0];
    assert(!strcmp(m->name, "CUTOFF") && m->record.number == 74 && m->record.to == 127 &&
           m->record.source == dk_midi_source(DK_MIDI_CC, 0));
    assert(reply.mappings[4].state == MAPPINGS_State_STATE_MODULE_NOT_LOADED ||
           reply.mappings[4].state == MAPPINGS_State_STATE_OTHER_MACHINE);
    reply = list(reply.next);
    assert(reply.mappings_count == 1 && reply.next == 0 &&
           (reply.mappings[0].record.target & 0x1f) == 16);
    assert(list(64).mappings_count == 0);
}

static void a_change_names_what_the_page_saw(void)
{
    midi_fake_sample();
    mappings_ListReply before = list(0);
    const mappings_Mapping *m = &before.mappings[1];
    assert(change(m, 90).refusal == MAPPINGS_Refusal_REFUSAL_NONE);
    assert(midi_fake.saved_slot == 1 && midi_fake.saved.number == 11 &&
           dk_midi_channel(&midi_fake.saved) == 2 && midi_fake.saved.from == 5 &&
           midi_fake.saved.to == 90 && midi_fake.saved.code == FAKE_DECAY);
    /* the same request again finds what it asked for */
    const int saves = midi_fake.saves;
    assert(change(m, 90).refusal == MAPPINGS_Refusal_REFUSAL_NONE && midi_fake.saves == saves);
    /* the values changed since the page saw them: nothing is written */
    assert(change(m, 30).refusal == MAPPINGS_Refusal_REFUSAL_CHANGED && midi_fake.saves == saves);
    assert(remove_mapping(m).refusal == MAPPINGS_Refusal_REFUSAL_CHANGED && midi_fake.used[1]);
    /* the slot was used again for the same knob with another CC number: the same */
    midi_fake_sample();
    before = list(0);
    midi_fake_stock(1, FAKE_DECAY, 80, 0, 0);
    assert(change(m, 30).refusal == MAPPINGS_Refusal_REFUSAL_CHANGED);
    assert(remove_mapping(m).refusal == MAPPINGS_Refusal_REFUSAL_CHANGED && midi_fake.used[1]);
    /* an empty slot: no change, and a delete has nothing to do */
    dk_midi_delete(1);
    assert(change(m, 30).refusal == MAPPINGS_Refusal_REFUSAL_CHANGED);
    assert(remove_mapping(m).refusal == MAPPINGS_Refusal_REFUSAL_NONE);
    assert(remove_mapping(&before.mappings[0]).refusal == MAPPINGS_Refusal_REFUSAL_NONE &&
           !midi_fake.used[0]);
}

static void learn_is_the_services(void)
{
    midi_fake_empty();
    mappings_WriteReply wrote = {0};
    static const mappings_LearnStartRequest start;
    mappings_LearnReply reply = {0};
    static const mappings_LearnRequest ask;
    assert(mappings_learn_start(0, &start, &wrote) == 0 && !wrote.refusal && midi_fake.starts == 1);
    assert(mappings_learn(0, &ask, &reply) == 0);
    assert(reply.stage == MAPPINGS_Stage_STAGE_KNOB && !reply.saved && !reply.name_len);
    midi_fake_stock(2, FAKE_CUTOFF, 74, 0, 3);
    midi_fake.learn.slot = 2;
    midi_fake.learn.mapping = midi_fake.row[2].mapping;
    memset(&reply, 0, sizeof reply);
    assert(mappings_learn(0, &ask, &reply) == 0);
    assert(reply.saved && reply.number == 74 && reply.track == 3 && !strcmp(reply.name, "CUTOFF"));
    static const mappings_LearnStopRequest stop;
    assert(mappings_learn_stop(0, &stop, &wrote) == 0 && midi_fake.stops == 1);
    midi_fake.refuse = DK_E_BUSY;
    assert(mappings_learn_start(0, &start, &wrote) == 0 &&
           wrote.refusal == MAPPINGS_Refusal_REFUSAL_BUSY);
}

int main(void)
{
    the_list_comes_in_pages();
    a_change_names_what_the_page_saw();
    learn_is_the_services();
    return 0;
}

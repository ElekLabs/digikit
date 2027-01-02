/* Host test of the saved scripts: the reader, the store and the list of generators, with the
 * reader of script_vm/ and files of the compiler. */
#undef NDEBUG
#include <assert.h>
#include <stdlib.h>
#include <string.h>

#include <dk/platform/files.h>

#include "fakes/fake-card-files.h"
#include "fakes/fake-log.h"
#include "fakes/fake-settings.h"
#include "generator/name_hash.h"
#include "generator/script_reader.h"
#include "generator/script_store.h"
#include "settings/track_settings.h"

static uint32_t shipped;

/* More steps than a reading of this card takes, one read at most in each step. */
static void read_all(void)
{
    for (uint32_t i = 0; i < 32u; ++i) {
        const uint32_t reads = fake_card_reads;
        script_reader_step();
        assert(fake_card_reads <= reads + 1u && "one file in a step");
    }
}

static void reread(void)
{
    script_reader_request();
    read_all();
}

static uint32_t id_of(const char *name)
{
    return script_store_find_name(name)->script_hash;
}

/* The saved part of the list, as "a,b". */
static const char *saved(void)
{
    static char text[512];
    text[0] = 0;
    for (uint32_t i = shipped; i < script_store_count(); ++i) {
        if (text[0])
            strcat(text, ",");
        strcat(text, script_store_at(i)->name);
    }
    return text;
}

static void a_card_with_no_folder_has_the_shipped_scripts_only(void)
{
    fake_card_folder = 0;
    script_reader_init((dk_files *)1);
    assert(script_reader_revision() == 0 && "not read yet");
    assert(script_reader_state() == SCRIPT_READING_RUNS);
    read_all();
    assert(script_reader_state() == SCRIPT_READING_COMPLETE);
    const uint32_t shipped_only = script_store_hash();
    assert(script_reader_revision() == shipped_only && script_store_count() == shipped);
    assert(!script_store_at(shipped));
    fake_card_folder = card;
}

static void the_saved_scripts_stand_after_the_shipped_ones_by_name(void)
{
    put_file("beta.script", "last.script");
    put_file("Alpha 2.script", "first.script");
    put_file("beta.gen", "first.gen");
    reread();
    assert(strcmp(saved(), "Alpha 2,beta") == 0);
    const mantra_script *g = script_store_find_name("beta");
    assert(g && script_store_find_name_hash(name_hash("beta")) == g);
    assert(!g->declared.reads_trigs && g->declared.param_count == 1);
    const script_vm_param *hits = &g->declared.params[0];
    assert(strcmp(hits->name, "hits") == 0 && hits->min == 0 && hits->default_value == 2 &&
           hits->max == SCRIPT_VM_LENGTH_BOUND);
    const mantra_script *fixed = script_store_find_name("Alpha 2");
    assert(fixed->declared.reads_trigs);
    assert(!script_store_is_shipped("beta"));
}

/* The revision says that the list is another one, also after a restart. */
static void a_replaced_file_has_a_new_id(void)
{
    const uint32_t before = id_of("beta");
    const uint32_t revision = script_reader_revision();
    reread();
    assert(id_of("beta") == before && script_reader_revision() == revision && "the same bytes");
    put_file("beta.script", "first.script");
    reread();
    assert(id_of("beta") != before && script_reader_revision() != revision);
    const uint32_t replaced = script_reader_revision();
    script_reader_init((dk_files *)1); /* a restart */
    read_all();
    assert(script_reader_revision() == replaced);
}

static void a_failed_read_keeps_the_script(void)
{
    const uint32_t before = id_of("beta");
    put_file("beta.script", "last.script");
    fake_card_read_result = DK_E_SHA;
    logs = 0;
    reread();
    assert(logs == 2 && id_of("beta") == before);
    fake_card_read_result = 0;
    reread();
    assert(id_of("beta") != before);
}

static void a_file_that_is_no_script_has_no_generator(void)
{
    put_bytes("beta.script", "last.script", 20);
    logs = 0;
    reread();
    assert(logs == 1 && strcmp(saved(), "Alpha 2") == 0);
    put_file("beta.script", "first.gen");
    reread();
    assert(strcmp(saved(), "Alpha 2") == 0 && "source text");
    put_bytes("beta.script", "first.script", 0);
    reread();
    assert("empty");
    remove_file("beta.script");
}

static void a_name_that_is_not_allowed_is_left_out(void)
{
    put_file("no.dot.script", "first.script");
    put_file("twenty one characters.script", "first.script");
    put_file("gravity.script", "first.script");
    logs = 0;
    reread();
    assert(logs == 3);
    assert(strcmp(saved(), "Alpha 2") == 0);
    remove_file("no.dot.script");
    remove_file("twenty one characters.script");
    remove_file("gravity.script");
    put_file("Twenty characters_-1.script", "first.script");
    reread();
    assert(script_store_find_name("Twenty characters_-1"));
    remove_file("Twenty characters_-1.script");
    reread();
}

static void names_that_differ_in_letter_case_only_are_one_name(void)
{
    put_file("Gravity.script", "first.script");
    logs = 0;
    reread();
    assert(logs == 1 && "the shipped script keeps its name");
    assert(strcmp(saved(), "Alpha 2") == 0);
    remove_file("Gravity.script");
    put_file("Beta.script", "first.script");
    fake_card_twin = "beta.script"; /* a host file system cannot hold both names */
    logs = 0;
    reread();
    assert(logs == 1 && strcmp(saved(), "Alpha 2,Beta") == 0);
    fake_card_twin = 0;
    remove_file("Beta.script");
    reread();
}

static void a_reading_that_fails_ends_and_keeps_the_scripts(void)
{
    put_file("beta.script", "first.script");
    reread();
    script_reader_request();
    fake_card_list_result = DK_E_NOMEM;
    assert(script_reader_state() == SCRIPT_READING_RUNS && "from the request on");
    script_reader_step();
    assert(script_reader_state() == SCRIPT_READING_FAILED);
    fake_card_list_result = 0;
    assert(strcmp(saved(), "Alpha 2,beta") == 0);
    script_reader_request();
    assert(script_reader_state() == SCRIPT_READING_RUNS);
    fake_card_poll_result = DK_E_LOST; /* the listing was released */
    read_all();
    assert(script_reader_state() == SCRIPT_READING_FAILED);
    assert(strcmp(saved(), "Alpha 2,beta") == 0);
    fake_card_poll_result = 0;
    fake_card_read_result = DK_E_BUSY;
    const uint32_t reads = fake_card_reads;
    reread();
    assert(fake_card_reads == reads + 1u && "no second file after a busy store");
    assert(script_reader_state() == SCRIPT_READING_FAILED);
    assert(strcmp(saved(), "Alpha 2,beta") == 0);
    fake_card_read_result = 0;
    reread();
    assert(script_reader_state() == SCRIPT_READING_COMPLETE);
    remove_file("beta.script");
    reread();
}

static void only_the_first_eight_by_name_are_kept(void)
{
    char name[32];
    for (char c = 'j'; c >= 'a'; --c) {
        snprintf(name, sizeof name, "%c.script", c);
        put_file(name, "first.script");
    }
    logs = 0;
    reread();
    assert(logs == 1);
    assert(strcmp(saved(), "Alpha 2,a,b,c,d,e,f,g") == 0);
    assert(fake_card_blocks == SCRIPT_STORE_MAX);
    remove_file("Alpha 2.script");
    reread();
    assert(strcmp(saved(), "a,b,c,d,e,f,g,h") == 0 && "a deleted file leaves the list");
    for (char c = 'a'; c <= 'j'; ++c) {
        snprintf(name, sizeof name, "%c.script", c);
        remove_file(name);
    }
    remove_file("beta.gen");
    reread();
    assert(script_store_count() == shipped && !fake_card_blocks);
}

static void a_listing_that_is_busy_is_asked_again_and_a_request_restarts_it(void)
{
    put_file("a.script", "first.script");
    const uint32_t revision = script_reader_revision();
    logs = 0;
    script_reader_request();
    fake_card_list_result = DK_E_BUSY;
    for (uint32_t i = 0; i < 4; ++i)
        script_reader_step();
    assert(script_reader_revision() == revision && !logs);
    assert(script_reader_state() == SCRIPT_READING_RUNS && "a busy listing is asked again");
    fake_card_list_result = 0;
    script_reader_step(); /* the listing starts */
    script_reader_request();
    script_reader_request();
    read_all();
    assert(strcmp(saved(), "a") == 0);
    script_store_clear();
    assert(!fake_card_blocks);
}

/* Bytes that mantra stored when spiral and gravity were C generators: spiral with density 9 and
 * offset 77, then gravity, chosen, with density 6 and the broken map. */
static void settings_of_c_generators_read_the_same(void)
{
    static const uint8_t stored[] = {0x01, 0x01, 0xd2, 0x09, 0xff, 0x45, 0xd2, 0x09, 0xff, 0x45,
                                     0x02, 0x72, 0xb9, 0x05, 0x9b, 0x0c, 0xdf, 0xa2, 0xef, 0xb1,
                                     0x04, 0xae, 0x43, 0x33, 0xd8, 0x02, 0x72, 0xb9, 0x05, 0x9b,
                                     0x12, 0x14, 0xc8, 0xd3, 0xca, 0x9a, 0x01};
    fake_settings_reset();
    track_settings_init(&fake_settings, 16);
    fake_settings_plant("t0", stored, sizeof stored);
    track_setting s;
    track_settings_read(0, &s);
    assert(s.on && s.generator == script_store_find_name("gravity"));
    assert(s.values[0] == 6 && s.values[1] == 2);
    track_set_result r;
    assert(track_settings_set(0, 1, script_store_find_name("spiral"), 0, 0,
                              track_settings_track_revision(0), &r) == DK_OK);
    track_settings_read(0, &s);
    assert(s.values[0] == 9 && s.values[1] == 77);
}

int main(int argc, char **argv)
{
    open_card(argc, argv);
    script_store_init();
    shipped = script_store_count();
    a_card_with_no_folder_has_the_shipped_scripts_only();
    the_saved_scripts_stand_after_the_shipped_ones_by_name();
    a_replaced_file_has_a_new_id();
    a_failed_read_keeps_the_script();
    a_file_that_is_no_script_has_no_generator();
    a_name_that_is_not_allowed_is_left_out();
    names_that_differ_in_letter_case_only_are_one_name();
    a_reading_that_fails_ends_and_keeps_the_scripts();
    only_the_first_eight_by_name_are_kept();
    a_listing_that_is_busy_is_asked_again_and_a_request_restarts_it();
    settings_of_c_generators_read_the_same();
    return 0;
}

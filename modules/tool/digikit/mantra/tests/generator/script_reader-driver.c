/* Host test of the saved scripts: the reader, the store and the list of generators, with the
 * reader of script_vm/ and files of the compiler. */
#undef NDEBUG
#include <assert.h>
#include <stdlib.h>
#include <string.h>

#include <dk/platform/files.h>

#include "fakes/fake-card-files.h"
#include "fakes/fake-log.h"
#include "generator/generators.h"
#include "generator/name_hash.h"
#include "generator/script_reader.h"
#include "generator/script_store.h"

static uint32_t built_in;

/* Steps the reader until a reading is complete, one read at most in each step. */
static void read_all(void)
{
    const uint32_t revision = script_reader_revision();
    for (uint32_t i = 0; script_reader_revision() == revision; ++i) {
        assert(i < 100 && "the reading ends");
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
    return generators_id(generators_find_name(name));
}

/* The saved part of the list, as "a,b". */
static const char *saved(void)
{
    static char text[512];
    text[0] = 0;
    for (uint32_t i = built_in; i < generators_count(); ++i) {
        if (text[0])
            strcat(text, ",");
        strcat(text, generators_at(i)->name);
    }
    return text;
}

static void a_card_with_no_folder_has_the_built_in_generators_only(void)
{
    fake_card_folder = 0;
    script_reader_init((dk_files *)1);
    assert(script_reader_revision() == 0 && "not read yet");
    read_all();
    assert(script_reader_revision() == 1 && generators_count() == built_in);
    assert(!generators_at(built_in));
    fake_card_folder = card;
}

static void the_scripts_stand_after_the_built_in_generators_by_name(void)
{
    put_file("beta.script", "last.script");
    put_file("Alpha 2.script", "first.script");
    put_file("beta.gen", "first.gen");
    reread();
    assert(strcmp(saved(), "Alpha 2,beta") == 0);
    const dk_generator_info *g = generators_find_name("beta");
    assert(g && generators_find_hash(name_hash("beta")) == g);
    assert(strcmp(g->label, "Beta") == 0 && g->script && !g->script->reads_trigs);
    assert(g->param_count == 1 && strcmp(g->params[0].name, "hits") == 0 &&
           strcmp(g->params[0].label, "Hits") == 0);
    assert(g->params[0].kind == DK_GENERATOR_LENGTH_VALUE && g->params[0].min == 0 &&
           g->params[0].max == 128 && g->params[0].default_value == 2);
    assert(generators_reads_trigs(generators_find_name("Alpha 2")));
    const dk_generator_info *fixed = generators_find_name("Alpha 2");
    assert(generators_find_id(generators_id(fixed)) == fixed);
    assert(generators_find_id(generators_id(g)) == g && g != fixed);
    assert(generators_find_id(generators_id(generators_at(0))) == generators_at(0));
    assert(!generators_is_built_in("beta"));
}

static void a_replaced_file_has_a_new_id(void)
{
    const uint32_t before = id_of("beta");
    reread();
    assert(id_of("beta") == before && "the same bytes");
    put_file("beta.script", "first.script");
    reread();
    assert(id_of("beta") != before);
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
    put_file("beta.script", "previous.script");
    logs = 0;
    reread();
    assert(logs == 1 && "it reads ctx.previous");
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
    assert(strcmp(saved(), "Alpha 2") == 0 && !generators_find_name("gravity")->script);
    remove_file("no.dot.script");
    remove_file("twenty one characters.script");
    remove_file("gravity.script");
    put_file("Twenty characters_-1.script", "first.script");
    reread();
    assert(generators_find_name("Twenty characters_-1"));
    remove_file("Twenty characters_-1.script");
    reread();
}

static void names_that_differ_in_letter_case_only_are_one_name(void)
{
    put_file("Gravity.script", "first.script");
    logs = 0;
    reread();
    assert(logs == 1 && "the built-in generator keeps its name");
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
    uint32_t revision = script_reader_revision();
    script_reader_request();
    fake_card_list_result = DK_E_NOMEM;
    script_reader_step();
    assert(script_reader_revision() == ++revision);
    fake_card_list_result = 0;
    script_reader_request();
    fake_card_poll_result = DK_E_LOST; /* the listing was released */
    script_reader_step();              /* the listing starts */
    script_reader_step();
    script_reader_step();
    assert(script_reader_revision() == ++revision);
    fake_card_poll_result = 0;
    fake_card_read_result = DK_E_BUSY;
    const uint32_t reads = fake_card_reads;
    reread();
    assert(fake_card_reads == reads + 1u && "no second file after a busy store");
    assert(strcmp(saved(), "Alpha 2,beta") == 0);
    fake_card_read_result = 0;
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
    assert(generators_count() == built_in && !fake_card_blocks);
}

static void a_listing_that_is_busy_is_asked_again_and_a_request_restarts_it(void)
{
    put_file("a.script", "first.script");
    const uint32_t revision = script_reader_revision();
    script_reader_request();
    fake_card_list_result = DK_E_BUSY;
    for (uint32_t i = 0; i < 4; ++i)
        script_reader_step();
    assert(script_reader_revision() == revision);
    fake_card_list_result = 0;
    script_reader_step(); /* the listing starts */
    script_reader_request();
    script_reader_request();
    read_all();
    assert(strcmp(saved(), "a") == 0);
    script_store_clear();
    assert(!fake_card_blocks);
}

int main(int argc, char **argv)
{
    open_card(argc, argv);
    built_in = dk_generators_count;
    a_card_with_no_folder_has_the_built_in_generators_only();
    the_scripts_stand_after_the_built_in_generators_by_name();
    a_replaced_file_has_a_new_id();
    a_failed_read_keeps_the_script();
    a_file_that_is_no_script_has_no_generator();
    a_name_that_is_not_allowed_is_left_out();
    names_that_differ_in_letter_case_only_are_one_name();
    a_reading_that_fails_ends_and_keeps_the_scripts();
    only_the_first_eight_by_name_are_kept();
    a_listing_that_is_busy_is_asked_again_and_a_request_restarts_it();
    return 0;
}

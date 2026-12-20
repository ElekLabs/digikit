/* Exercise tool routing around the Rust key walker. The walker, stock
 * tails and tool callback are counters. */
#include <assert.h>
#include <dk/platform/tool_view.h>

static struct {
    void *owner;
    uint32_t delivered;
} tool_view_client;

static uint8_t controller, view;
static uint32_t key[5], background, subscriber, walker, main_key, main_tail, abandoned;
static int consume_background, consume_subscriber, consume_main, visit_main;

static int32_t dispatch(uint32_t scope, const uint32_t *event)
{
    assert(event == key);
    if (!tool_view_client.owner)
        return 0;
    if (scope == DK_TOOL_BACKGROUND) {
        ++background;
        return consume_background;
    }
    if (scope == DK_TOOL_MAIN) {
        tool_view_client.delivered = 1;
        ++main_key;
        return consume_main;
    }
    assert(scope == DK_TOOL_ABANDONED);
    ++abandoned;
    return 0;
}
uint32_t key_walk(void *vc, const void *event)
{
    assert(vc == &controller && event == key);
    ++subscriber;
    return consume_subscriber;
}
static int32_t tool_original_main_key(uint8_t *v, const uint32_t *event)
{
    assert(v == &view && event == key);
    ++main_tail;
    return 17;
}
static int32_t tool_original_view_route(uint8_t *, const uint32_t *);
#include "../src/key-route.inc"

static int32_t tool_original_view_route(uint8_t *vc, const uint32_t *event)
{
    assert(vc == &controller && event == key);
    ++walker;
    return visit_main ? tool_main_key(&view, event) : 23;
}

int main(void)
{
    for (unsigned i = 0; i < 64; ++i) {
        int loaded = i & 1, down = (i >> 1) & 1;
        consume_background = (i >> 2) & 1;
        consume_subscriber = (i >> 3) & 1;
        visit_main = (i >> 4) & 1;
        consume_main = (i >> 5) & 1;
        tool_view_client.owner = loaded ? &view : 0;
        tool_view_client.delivered = 1; /* A previous delivery must not mask a release. */
        key[4] = down;
        background = subscriber = walker = main_key = main_tail = abandoned = 0;
        int32_t result = tool_view_route(&controller, key);
        unsigned offered = !(loaded && consume_background);
        unsigned passed = offered && !consume_subscriber;
        unsigned delivered = passed && visit_main;
        assert(background == (unsigned)loaded && subscriber == offered);
        assert(walker == passed && main_key == (loaded && delivered));
        assert(main_tail == (delivered && !(loaded && consume_main)));
        assert(abandoned == (loaded && offered && !delivered && !down));
        assert(result == (main_tail ? 17 : passed && !visit_main ? 23 : 1));
    }
    consume_subscriber = 0;
    tool_view_client.owner = 0;
    walker = main_tail = 0;
    assert(tool_view_route(&controller, key) == 17);
    assert(walker == 1 && main_tail == 1);
}

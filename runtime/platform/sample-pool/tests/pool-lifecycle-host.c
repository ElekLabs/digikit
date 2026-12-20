/* Execute the production adapter with a fake native boundary. Native audio,
 * storage and project layout are deliberately outside this host test. */
#include <assert.h>
#include <stdint.h>
#include <string.h>
#define SP_DT2_NATIVE_H
static uint32_t cache[4096], durable[4096];
static const uint32_t *keys(void)
{
    return cache;
}
static const uint32_t *durable_keys(void)
{
    return durable;
}
static const uint32_t *vector(void)
{
    static const uint32_t v[2];
    return v;
}
static const int32_t *slot_map(void)
{
    static const int32_t v[1024];
    return v;
}
static const uint8_t *stereo_flags(void)
{
    static const uint8_t v[1024];
    return v;
}
#include "../src/cf/dt2/pool.c"

const uint32_t sp_dev_slot_floor = 1008;
const uint8_t sp_dsp_pool_base = 0;
static uintptr_t queued_step, queued_done;
static uint8_t *queued_arg;
static uint32_t full, releases, notifications, lost, reads;
static int32_t last_result;
static uint32_t expected_clients;
static uint32_t clear_polls, clear_sleeps, clear_calls, clear_ends, pre_calls, post_calls;
uint32_t dkrt_irq_mask(void)
{
    return 0;
}
void dkrt_irq_restore(uint32_t sr)
{
    (void)sr;
}
static void check_clear_begin(void)
{
    assert(clearing && reservations.closed);
}
uint32_t dkrt_clear_ui_progress(void)
{
    return 1;
}
void dk_fw_rtos_sleep_us(uint32_t us)
{
    assert(us == 1000);
    assert(!clear_calls);
    ++clear_sleeps;
    worker_running = 0; // fake native step finishes independently of UI delivery
}
static void client_quiesce(void *context)
{
    (void)context;
    dkslots_lease next;
    assert(clearing && reservations.closed && !clear_calls);
    assert(dkslots_claim(DKSLOTS_CAPTURE, 1023, 1023, &next) == DKPOOL_E_CONTRACT);
    ++pre_calls;
}
static void client_cleared(void *context)
{
    (void)context;
    dkslots_lease next;
    assert(clearing && clear_calls == 1);
    assert(dkslots_claim(DKSLOTS_CAPTURE, 1023, 1023, &next) == DKPOOL_E_CONTRACT);
    ++post_calls;
}
void sp_original_clear(void)
{
    assert(!worker_running && clear_polls >= 3 && pre_calls == expected_clients);
    assert(!releases);
    ++clear_calls;
    memset(cache, 0xff, sizeof cache);
}
static int32_t drain(uint32_t end)
{
    if (end) {
        ++clear_ends;
        return 1;
    }
    check_clear_begin();
    return ++clear_polls >= 3;
}

int32_t dkrt_job_post(uintptr_t step_fn, uintptr_t done_fn, uint8_t *arg)
{
    if (full || queued_step)
        return -1;
    queued_step = step_fn;
    queued_done = done_fn;
    queued_arg = arg;
    return 1;
}
int32_t dkrt_job_cancel(uint32_t id)
{
    (void)id;
    return 0;
}
void dkrt_pool_done(uint32_t req, int32_t result)
{
    assert(req == 7);
    ++notifications;
    last_result = result;
}
void dkrt_pool_lost(void)
{
    ++lost;
}
void dk_fw_samples_slot_release(uint32_t slot)
{
    ++releases;
    cache[slot * 4] = UINT32_MAX;
}
int32_t dk_fw_samples_loader_load(const uint32_t *key, uint32_t slot)
{
    (void)key;
    (void)slot;
    assert(0);
    return -1;
}
int32_t dk_fw_storage_path_open(const uint8_t *path, const uint8_t *mode, uint32_t *handle)
{
    (void)path;
    (void)mode;
    (void)handle;
    ++reads;
    return -1;
}
int32_t dk_fw_storage_path_read(uint8_t *out, uint32_t n, uint32_t *handle)
{
    (void)out;
    (void)n;
    (void)handle;
    assert(0);
    return -1;
}
int32_t dk_fw_storage_path_close(uint32_t *handle)
{
    (void)handle;
    assert(0);
    return -1;
}
int32_t dk_fw_storage_directory_metadata(uint32_t id, uint32_t *out)
{
    (void)id;
    (void)out;
    assert(0);
    return -1;
}

static void complete(void)
{
    assert(queued_step);
    dkrt_job_step run = (dkrt_job_step)queued_step;
    dkrt_job_done finish = (dkrt_job_done)queued_done;
    uint8_t *arg = queued_arg;
    queued_step = queued_done = 0;
    queued_arg = 0;
    int32_t status = run(arg);
    finish(arg, status);
}

static dkpool_handle owned(uint32_t slot)
{
    dkslots_lease lease;
    assert(dkslots_claim(DKSLOTS_FILE, slot, slot, &lease) == 0);
    slot_token[slot] = lease.token;
    set_slot(slot, SL_OWNED);
    cache[slot * 4] = 17;
    dkpool_handle handle = {.id = slot, .token = lease.token};
    return handle;
}

volatile uintptr_t sp_slot_pool_done = (uintptr_t)dkrt_pool_done;
volatile uintptr_t sp_slot_pool_lost = (uintptr_t)dkrt_pool_lost;
volatile uintptr_t sp_slot_pool_drain = (uintptr_t)drain;

int main(int argc, char **argv)
{
    assert(argc == 2);
    memset(cache, 0xff, sizeof cache);
    memset(durable, 0xff, sizeof durable);
    if (!strcmp(argv[1], "native-geometry")) {
        /* Coupled OS1.17 loader observation, native-06/take-0-geometry.json:
         * CPU block=0x6400, extent=0xc000; DSP planes=0x6020,0xc020.
         * Both 12000-frame planes matched the independent input exactly. */
        dkpool_handle h;
        assert(sp_geometry(0x8422b9c8u, 0x6400, 0xc000, 1, 48000, 48080, &h) == 0);
        assert(h.base_l == sp_nw32(0x842319e8u));
        assert(h.base_r == sp_nw32(0x842379e8u));
        assert(h.frames == 12000 && h.channels == 2);
        assert(sp_geometry(0x8422b9c8u, 1023, 8192, 0, 2000, 2080, &h) == DKPOOL_E_FORMAT);
        assert(sp_geometry(0x8422b9c8u, SP_POOL_LIMIT - 4, 8192, 0, 2000, 2080, &h) ==
               DKPOOL_E_FORMAT);
    } else if (!strcmp(argv[1], "release-retry")) {
        dkpool_handle h = owned(1023);
        dkslots_lease lease = file_lease(h.id), other;
        full = 1;
        dkpool_release(&h);
        dkpool_tick();
        dkpool_tick();
        assert(!releases && cache[h.id * 4] == 17);
        assert(dkslots_check(&lease) == 0);
        assert(dkslots_claim(DKSLOTS_CAPTURE, h.id, h.id, &other) == DKPOOL_E_POOL);
        full = 0;
        dkpool_tick();
        assert(queued_step && !releases);
        complete();
        assert(releases == 1 && dkslots_check(&lease) == 0);
        dkpool_tick();
        assert(dkslots_check(&lease) == DKPOOL_E_LOST);
        assert(dkslots_claim(DKSLOTS_CAPTURE, h.id, h.id, &other) == 0);
        dkpool_release(&h);
        assert(!queued_step && dkslots_check(&other) == 0);
    } else if (!strcmp(argv[1], "cancel-queued") || !strcmp(argv[1], "read-failure")) {
        dkpool_handle h;
        dkslots_lease capture, other;
        assert(dkslots_claim(DKSLOTS_CAPTURE, 1023, 1023, &capture) == 0);
        assert(dkpool_load(7, 0, (const uint8_t *)"/sample", &h) == DKPOOL_QUEUED);
        assert(dkslots_claim(DKSLOTS_CAPTURE, 1022, 1022, &other) == DKPOOL_E_POOL);
        int cancel = !strcmp(argv[1], "cancel-queued");
        if (cancel)
            dkpool_cancel(7);
        assert(notifications == 0);
        complete();
        assert(notifications == 0); /* completion is delivered only by tick */
        dkpool_tick();
        assert(notifications == 1 && reads == (uint32_t)!cancel);
        assert(last_result == (cancel ? DKPOOL_E_LOST : DKPOOL_E_NOT_FOUND));
        assert(dkslots_check(&capture) == 0);
        assert(dkslots_claim(DKSLOTS_CAPTURE, 1022, 1022, &other) == 0);
        dkpool_tick();
        assert(notifications == 1 && releases == 0);
    } else if (!strcmp(argv[1], "clear-pending")) {
        dkpool_handle h;
        dkslots_lease capture, next;
        assert(dkslots_claim(DKSLOTS_CAPTURE, 1023, 1023, &capture) == 0);
        assert(dkpool_load(7, 0, (const uint8_t *)"/sample", &h) == DKPOOL_QUEUED);
        dkslots_close();
        dkpool_cancel(7);
        assert(dkslots_after_clear() == DKPOOL_E_CONTRACT);
        complete();
        assert(!reads && !releases && !notifications);
        assert(dkslots_after_clear() == DKPOOL_E_CONTRACT); /* UI completion pending */
        dkpool_tick();
        assert(notifications == 1 && last_result == DKPOOL_E_LOST);
        assert(dkslots_check(&capture) == 0);
        assert(dkslots_after_clear() == 0);
        assert(dkslots_check(&capture) == DKPOOL_E_LOST);
        assert(dkslots_claim(DKSLOTS_CAPTURE, 1023, 1023, &next) == 0);
        assert(next.token != capture.token);
        assert(dkslots_end(&capture) == DKPOOL_E_LOST);
        assert(dkslots_release(&capture) == DKPOOL_E_LOST);
        assert(dkslots_check(&next) == 0);
    } else if (!strcmp(argv[1], "coordinated-clear")) {
        static const dkpool_lifecycle first = {client_quiesce, client_cleared, 0};
        static const dkpool_lifecycle second = {client_quiesce, client_cleared, (void *)1};
        assert(dkpool_lifecycle_register(&first) == 0);
        assert(dkpool_lifecycle_register(&first) == 0);
        assert(dkpool_lifecycle_register(&second) == 0);
        expected_clients = 2;
        dkpool_handle old = owned(1023), pending;
        dkslots_lease old_lease = file_lease(old.id), next;
        assert(dkpool_load(7, 0, (const uint8_t *)"/sample", &pending) == DKPOOL_QUEUED);
        worker_running = 1;
        sp_clear();
        assert(clear_calls == 1 && clear_sleeps == 2 && clear_polls == 3);
        assert(clearing && !clear_ends && !post_calls);
        dkpool_tick();
        assert(clearing && !clear_ends); // queued old job still owns completion
        assert(dkslots_claim(DKSLOTS_CAPTURE, 1023, 1023, &next) < 0);
        dkpool_release(&old); // cannot dispatch a release during clear
        complete();
        assert(!reads && !releases && !notifications);
        dkpool_tick();
        assert(notifications == 1 && last_result == DKPOOL_E_LOST);
        assert(!clearing && clear_ends == 1 && post_calls == 2);
        assert(dkslots_check(&old_lease) == DKPOOL_E_LOST);
        assert(dkslots_claim(DKSLOTS_CAPTURE, 1023, 1023, &next) == 0);
        assert(next.token != old_lease.token);
        dkpool_tick();
        assert(clear_ends == 1 && post_calls == 2 && !releases);
    } else if (!strcmp(argv[1], "external-loss")) {
        dkpool_handle a = owned(1023), b = owned(1022);
        dkslots_lease a_lease = file_lease(a.id), b_lease = file_lease(b.id);
        cache[a.id * 4] = UINT32_MAX;
        dkpool_tick();
        assert(lost == 1 && dkslots_check(&a_lease) == DKPOOL_E_LOST);
        /* A reset notification only queues DSP CLOSE. It cannot authorize a
         * native release of backing still read by a previous voice. */
        assert(dkslots_check(&b_lease) == 0 && !queued_step);
        assert(dkpool_check(&b) == DKPOOL_E_LOST);
        dkslots_lease replacement;
        assert(dkslots_claim(DKSLOTS_CAPTURE, b.id, b.id, &replacement) == DKPOOL_E_POOL);
        dkpool_release(&b);
        dkpool_tick();
        assert(!queued_step && !releases && dkslots_check(&b_lease) == 0);
        cache[b.id * 4] = UINT32_MAX; /* actual native whole-clear */
        dkpool_tick();
        assert(!releases && dkslots_check(&b_lease) == DKPOOL_E_LOST);
        assert(dkslots_claim(DKSLOTS_CAPTURE, b.id, b.id, &replacement) == 0);
        dkpool_release(&b);
        assert(!queued_step && dkslots_check(&replacement) == 0);
    } else if (!strcmp(argv[1], "lifecycle-registration")) {
        dkpool_lifecycle clients[5];
        assert(dkpool_lifecycle_register(0) == DKPOOL_E_CONTRACT);
        dkpool_lifecycle incomplete = {client_quiesce, 0, 0};
        assert(dkpool_lifecycle_register(&incomplete) == DKPOOL_E_CONTRACT);
        for (uint32_t i = 0; i < 5; ++i)
            clients[i] = (dkpool_lifecycle){client_quiesce, client_cleared, (void *)(uintptr_t)i};
        for (uint32_t i = 0; i < 4; ++i)
            assert(dkpool_lifecycle_register(&clients[i]) == 0);
        assert(dkpool_lifecycle_register(&clients[4]) == DKPOOL_E_POOL);
        assert(dkpool_lifecycle_register(&clients[0]) == 0);
        clients[0].context = (void *)99;
        assert(dkpool_lifecycle_register(&clients[0]) == DKPOOL_E_CONTRACT);
        clients[0].context = 0;
        clearing = 1;
        assert(dkpool_lifecycle_register(&clients[0]) == DKPOOL_E_CONTRACT);
        clearing = 0;
        reservations.closed = 1;
        assert(dkpool_lifecycle_register(&clients[0]) == DKPOOL_E_CONTRACT);
    } else if (!strcmp(argv[1], "clear-without-client")) {
        sp_clear();
        dkpool_tick();
        assert(clear_calls == 1 && clear_ends == 1 && !clearing);
        assert(!pre_calls && !post_calls);
    } else
        assert(0);
    return 0;
}

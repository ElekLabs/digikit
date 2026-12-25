/**
 * @file dk/runtime/query.h
 *
 * The query table lists the queries that the Workbench can send to your module.
 *
 * You give it to `dk_workbench_register_queries`. patchkit generates the table and the handler prototypes from `workbench/<name>.proto`, so a module does not write it by hand.
 * `method` is the position of the method in the `service` of the schema, from 1. `call` reads the request, runs your handler and writes the reply to `out`. On entry, `*out_len` is the size of `out`. On return, it is the size of the reply.
 * `call` returns 0, DK_E_FORMAT (the request is not valid), DK_E_TOO_BIG (the reply does not fit) or the negative code of your handler.
 *
 * Limits: the device does not check that strings are UTF-8. */
#ifndef DK_QUERY_H
#define DK_QUERY_H
#include <stdint.h>
#include <dk/shared/imports.h>

/* For maintainers: see docs/MODULE-AUTHORING.md "Queries". The layout is explicit because the ColdFire compiler aligns pointers to 2 bytes (no -malign-int): 8 bytes in the module and in the runtime, on any 2-byte boundary. */
/** One query: the function and its method number. The type is declared in <dk/shared/handles.h>. */
struct dk_workbench_query {
    int32_t (*call)(
        dk_module_ctx *, const uint8_t *in, uint32_t in_len, uint8_t *out,
        uint32_t *out_len); /**< reads the request, runs the handler and writes the reply */
    uint8_t method;         /**< the position of the method in the `service`, from 1 */
    uint8_t reserved[3];    /**< zero */
};
/* The check runs only on the device build: a build for the computer has other pointer sizes. */
#if UINTPTR_MAX == 0xffffffffu
_Static_assert(sizeof(dk_workbench_query) == 8, "dk_workbench_query is 8 bytes");
#endif
#endif

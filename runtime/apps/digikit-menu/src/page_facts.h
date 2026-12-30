/* page_facts.h: the facts of the read-only pages. Hand-written. */
#ifndef PAGE_FACTS_H
#define PAGE_FACTS_H
#include <stdint.h>

void safe_notice(void);
/* Why safe mode is on, or NULL. */
const char *safe_why(void);
void page_refused(const char *title);
void open_about(void);
void open_health(void);
void open_memory(void);
/* The UI loop's per-pass call while HEALTH is open. */
void dk_poll(void);

#endif

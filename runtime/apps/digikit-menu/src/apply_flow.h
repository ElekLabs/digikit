/* apply_flow.h: the browser source's NO and close. Hand-written. */
#ifndef APPLY_FLOW_H
#define APPLY_FLOW_H

/* NO at the list: 0 to close the view, 1 while a question is asked. */
int browser_back(void *ctx);
/* The browser view is gone. */
void browser_closed(void *ctx);

#endif

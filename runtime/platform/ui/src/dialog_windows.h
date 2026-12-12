/* The confirm, choice and message dialogs and the toast of core/ui (dk_ui_confirm, dk_ui_choice, dk_ui_message, dk_ui_toast). */
#ifndef DK_UI_DIALOG_WINDOWS_H
#define DK_UI_DIALOG_WINDOWS_H
#include <stdint.h>

/* The owner unloads: its open dialog keeps no answer function. */
void ui_dialog_windows_drop_owner(uintptr_t owner);

/* Once per UI pass: a message that waited for another dialog opens when the dialog is gone. */
void ui_dialog_windows_pass(void);
/* 1 while a message waits (the per-pass poll stays on the list). */
uint32_t ui_dialog_windows_pending(void);

#endif

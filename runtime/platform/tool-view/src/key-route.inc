/* Shared key routing. A consumer ends the walk. An undelivered release
 * also clears any held gesture without replaying the stock action. */
int32_t tool_main_key(uint8_t *view, const uint32_t *event)
{
    return dispatch(DK_TOOL_MAIN, event) ? 1 : tool_original_main_key(view, event);
}
extern uint32_t key_walk(void *controller, const void *event);
static int32_t route_keys(uint8_t *controller, const uint32_t *event)
{
    return key_walk(controller, event) ? 1 : tool_original_view_route(controller, event);
}
int32_t tool_view_route(uint8_t *controller, const uint32_t *event)
{
    if (!tool_view_client.owner)
        return route_keys(controller, event);
    if (dispatch(DK_TOOL_BACKGROUND, event))
        return 1;
    tool_view_client.delivered = 0;
    int32_t result = route_keys(controller, event);
    if (!tool_view_client.delivered && !(event[4] & 1u))
        dispatch(DK_TOOL_ABANDONED, event);
    return result;
}

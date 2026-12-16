/* Included only by the generated-protocol integration build. Transfer the
 * opaque token through the fixture's private directory, never a captured log. */
#include "activation.h"
static struct xdg_activation_v1 *activation;
static int arm_activation;

static void granted(void *d, struct xdg_activation_token_v1 *obj, const char *token) {
    const char *file = getenv("AURORA_ACTIVATION_FILE");
    assert(file);
    FILE *out = fopen(file, "wx");
    assert(out && fputs(token, out) >= 0 && fclose(out) == 0);
    xdg_activation_token_v1_destroy(obj);
    puts("gesture token delivered");
}
static const struct xdg_activation_token_v1_listener token_events = {.done=granted};

static void issue(uint32_t serial) {
    struct xdg_activation_token_v1 *obj = xdg_activation_v1_get_activation_token(activation);
    xdg_activation_token_v1_add_listener(obj, &token_events, NULL);
    if (serial) xdg_activation_token_v1_set_serial(obj, serial, input_seat);
    xdg_activation_token_v1_set_surface(obj, surface);
    xdg_activation_token_v1_commit(obj);
}
static void redeem(void) {
    char buf[256];
    const char *file = getenv("AURORA_ACTIVATION_FILE");
    assert(file);
    FILE *in = fopen(file, "r");
    assert(in && fgets(buf, sizeof(buf), in));
    fclose(in);
    xdg_activation_v1_activate(activation, buf, surface);
    assert(wl_display_roundtrip(display) >= 0);
    puts("activation processed");
}

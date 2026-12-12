/* Reuse the native probe's SHM allocator, XDG popup helpers and input
 * listeners. */
#define main pattern_main
#include "pattern.c"
#undef main
#include "layer.h"
static struct zwlr_layer_shell_v1 *layers;
static struct zwlr_layer_surface_v1 *role;
static struct wl_surface *root;
static void globals(void *d, struct wl_registry *r, uint32_t n, const char *i,
                    uint32_t v) {
  global(d, r, n, i, v);
  if (!strcmp(i, "zwlr_layer_shell_v1"))
    layers = wl_registry_bind(r, n, &zwlr_layer_shell_v1_interface, 4);
}
static void cfg(void *d, struct zwlr_layer_surface_v1 *l, uint32_t serial,
                uint32_t w, uint32_t h) {
  printf("layer configure %u %u\n", w, h);
  zwlr_layer_surface_v1_ack_configure(l, serial);
  paint(root, w, h, 0xffe3974c);
}
static void layer_closed(void *d, struct zwlr_layer_surface_v1 *l) {
  puts("closed");
}
static const struct zwlr_layer_surface_v1_listener listener = {cfg,
                                                               layer_closed};
static void settings(void) {
  zwlr_layer_surface_v1_set_size(role, 0, 26);
  zwlr_layer_surface_v1_set_anchor(role, 13);
  zwlr_layer_surface_v1_set_margin(role, 4, 0, 0, 0);
  zwlr_layer_surface_v1_set_exclusive_zone(role, 26);
  zwlr_layer_surface_v1_set_keyboard_interactivity(role, 2);
}
int main(void) {
  setbuf(stdout, NULL);
  display = wl_display_connect(NULL);
  assert(display);
  struct wl_registry *r = wl_display_get_registry(display);
  wl_registry_add_listener(
      r, &(const struct wl_registry_listener){globals, removed}, NULL);
  assert(wl_display_roundtrip(display) >= 0);
  assert(wl_display_roundtrip(display) >= 0);
  assert(layers && shell);
  xdg_wm_base_add_listener(shell, &(const struct xdg_wm_base_listener){ping},
                           NULL);
  struct wl_output *right = NULL;
  for (unsigned i = 0; i < nout; i++)
    if (!strcmp(outputs[i].name, "aurora-1"))
      right = outputs[i].wl;
  assert(right);
  root = wl_compositor_create_surface(compositor);
  wl_surface_add_listener(root, &members, NULL);
  role = zwlr_layer_shell_v1_get_layer_surface(layers, root, right, 2,
                                               "aurora-layer-test");
  zwlr_layer_surface_v1_add_listener(role, &listener, NULL);
  settings();
  wl_surface_commit(root);
  for (;;) {
    assert(wl_display_dispatch_pending(display) >= 0 &&
           wl_display_flush(display) >= 0);
    struct pollfd fds[] = {{wl_display_get_fd(display), POLLIN, 0},
                           {0, POLLIN, 0}};
    assert(poll(fds, 2, -1) > 0);
    if (fds[0].revents)
      dispatch();
    if (!fds[1].revents)
      continue;
    char c;
    if (read(0, &c, 1) != 1 || c == 'q')
      break;
    if (c == 'u')
      wl_surface_attach(root, NULL, 0, 0);
    if (c == 'm')
      settings();
    if (c == 'p') {
      struct popup *p = &pop[0];
      p->color = 0xff2134df;
      p->wl = wl_compositor_create_surface(compositor);
      p->xdg = xdg_wm_base_get_xdg_surface(shell, p->wl);
      struct xdg_positioner *pos = position(0, 18, 15);
      p->role = xdg_surface_get_popup(p->xdg, NULL, pos);
      xdg_surface_add_listener(p->xdg, &pop_xdg_events, p);
      xdg_popup_add_listener(p->role, &pop_events, p);
      zwlr_layer_surface_v1_get_popup(role, p->role);
      wl_surface_commit(p->wl);
      xdg_positioner_destroy(pos);
    }
    if (c == 'd')
      popup_drop();
    if (c >= '0' && c <= '3') {
      zwlr_layer_surface_v1_set_layer(role, c - '0');
      zwlr_layer_surface_v1_set_anchor(role, 5);
      zwlr_layer_surface_v1_set_margin(role, 90, 0, 0, 90);
      zwlr_layer_surface_v1_set_size(role, 80, 60);
      zwlr_layer_surface_v1_set_exclusive_zone(role, -1);
    }
    if (c == 'e')
      zwlr_layer_surface_v1_set_keyboard_interactivity(role, 1);
    if (c == 'i') {
      struct wl_region *empty = wl_compositor_create_region(compositor);
      wl_surface_set_input_region(root, empty);
      wl_region_destroy(empty);
    }
    wl_surface_commit(root);
    assert(wl_display_roundtrip(display) >= 0);
    printf("processed %c\n", c);
  }
  popup_drop();
  zwlr_layer_surface_v1_destroy(role);
  /* GTK4 tears down its role before the last bufferless surface commit. */
  wl_surface_attach(root, NULL, 0, 0);
  wl_surface_commit(root);
  assert(wl_display_roundtrip(display) >= 0);
  wl_surface_destroy(root);
  assert(wl_display_roundtrip(display) >= 0);
  wl_display_disconnect(display);
}

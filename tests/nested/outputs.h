/* Native probe: record actual wl_output names and membership events. */
struct test_output {
  struct wl_output *wl;
  char name[80];
};
static struct test_output outputs[16];
static unsigned nout;
static void out_name(void *data, struct wl_output *o, const char *name) {
  snprintf(((struct test_output *)data)->name, 80, "%s", name);
  printf("output %s\n", name);
}
static void out_geo(void *d, struct wl_output *o, int x, int y, int w, int h,
                    int sub, const char *make, const char *model,
                    int transform) {}
static void out_mode(void *d, struct wl_output *o, unsigned f, int w, int h,
                     int rate) {}
static void out_done(void *d, struct wl_output *o) {}
static void out_scale(void *d, struct wl_output *o, int n) { printf("output scale %d %s\n", n, ((struct test_output *)d)->name); }
static void out_desc(void *d, struct wl_output *o, const char *s) {}
static const struct wl_output_listener out_events = {
    out_geo, out_mode, out_done, out_scale, out_name, out_desc};
static void output_global(struct wl_registry *r, uint32_t name,
                          uint32_t version) {
  if (nout >= 16)
    return;
  struct test_output *entry = &outputs[nout++];
  entry->wl = wl_registry_bind(r, name, &wl_output_interface,
                               version < 4 ? version : 4);
  wl_output_add_listener(entry->wl, &out_events, entry);
}
static void member_enter(void *d, struct wl_surface *s, struct wl_output *o) {
  if (o)
    printf("output enter %s\n",
           ((struct test_output *)wl_output_get_user_data(o))->name);
}
static void member_leave(void *d, struct wl_surface *s, struct wl_output *o) {
  if (o)
    printf("output leave %s\n",
           ((struct test_output *)wl_output_get_user_data(o))->name);
}
static const struct wl_surface_listener members = {.enter = member_enter,
                                                   .leave = member_leave};

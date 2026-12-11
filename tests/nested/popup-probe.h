/* Included in the native SHM probe: independent v3 xdg_surface listeners for
 * each popup, so nested configures and reposition tokens cannot be confused. */
struct popup {
    struct wl_surface *wl;
    struct xdg_surface *xdg;
    struct xdg_popup *role;
    int width, height;
    uint32_t color;
};
static struct popup pop[2];
static void pop_size(void *data, struct xdg_popup *p, int x, int y, int w, int h) {
    struct popup *slot = data;
    slot->width = w; slot->height = h;
    printf("popup geometry %d %d %d %d\n", x,y,w,h);
}
static void pop_done(void *data, struct xdg_popup *p) { printf("popup done %td\n", (struct popup*)data-pop); }
static void repositioned(void *data, struct xdg_popup *p, uint32_t token) { printf("repositioned %u\n", token); }
static const struct xdg_popup_listener pop_events = {pop_size, pop_done, repositioned};
static void pop_configure(void *data, struct xdg_surface *xdg, uint32_t serial) {
    struct popup *slot = data;
    xdg_surface_ack_configure(xdg, serial);
    paint(slot->wl, slot->width, slot->height, slot->color);
}
static const struct xdg_surface_listener pop_xdg_events = {pop_configure};
static struct xdg_positioner *position(int i, int x, int y) {
    struct xdg_positioner *p = xdg_wm_base_create_positioner(shell);
    xdg_positioner_set_size(p,i ? 24 : 64,i ? 20 : 56);
    xdg_positioner_set_anchor_rect(p,x-1,y-1,1,1);
    xdg_positioner_set_anchor(p,XDG_POSITIONER_ANCHOR_BOTTOM_RIGHT);
    xdg_positioner_set_gravity(p,XDG_POSITIONER_GRAVITY_BOTTOM_RIGHT);
    xdg_positioner_set_constraint_adjustment(p,XDG_POSITIONER_CONSTRAINT_ADJUSTMENT_FLIP_X | XDG_POSITIONER_CONSTRAINT_ADJUSTMENT_SLIDE_Y);
    xdg_positioner_set_reactive(p);
    return p;
}
static void popup_open(int i, int grab) {
    struct popup *slot = &pop[i];
    assert(!slot->role);
    struct xdg_positioner *p = position(i,i ? 10 : 18,i ? 8 : 15);
    slot->color = i ? 0xffffbc11 : 0xff2134df;
    slot->wl = wl_compositor_create_surface(compositor);
    slot->xdg = xdg_wm_base_get_xdg_surface(shell,slot->wl);
    slot->role = xdg_surface_get_popup(slot->xdg,i ? pop[0].xdg : root_xdg,p);
    xdg_surface_add_listener(slot->xdg,&pop_xdg_events,slot);
    xdg_popup_add_listener(slot->role,&pop_events,slot);
    if (grab) xdg_popup_grab(slot->role,input_seat,press_serial);
    wl_surface_commit(slot->wl);
    xdg_positioner_destroy(p);
}
static void popup_drop(void) {
    for (int i=1;i>=0;--i) if (pop[i].role) {
        xdg_popup_destroy(pop[i].role); xdg_surface_destroy(pop[i].xdg); wl_surface_destroy(pop[i].wl);
        pop[i]=(struct popup){0};
    }
}

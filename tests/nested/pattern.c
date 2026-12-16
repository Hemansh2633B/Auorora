/* Native xdg-shell v3 protocol probe. The driver sequences quiescent frames via stdin. */
#define _GNU_SOURCE
#include <assert.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wayland-client.h>
#include "xdg-shell.h"

static struct wl_display *display;
static struct wl_compositor *compositor;
static struct wl_shm *shm;
static struct xdg_wm_base *shell;
static struct wl_surface *surface;
static int configured, framed, painted_w, painted_h;
static uint32_t root_color, deferred_serial;
static int defer_ack;

static struct xdg_surface *root_xdg;
static struct xdg_toplevel *top;
static struct wl_seat *input_seat;
#ifdef AURORA_ACTIVATION_PROBE
#include "activation-probe.h"
#endif
static uint32_t press_serial;
static int request_drag, follow_size, width_hint, height_hint;
static void paint(struct wl_surface *, int, int, uint32_t);

/* Bind v1 so the listener set is fixed regardless of the host libwayland version. */
static struct wl_keyboard *keyboard;
static struct wl_pointer *pointer;
static void keymap(void *d, struct wl_keyboard *k, uint32_t fmt, int fd, uint32_t bytes) { close(fd); }
static void enter_key(void *d, struct wl_keyboard *k, uint32_t serial, struct wl_surface *s, struct wl_array *keys) {
    assert(serial && s);
    puts(s == surface ? "keyboard enter" : "popup keyboard enter");
}
static void leave_key(void *d, struct wl_keyboard *k, uint32_t serial, struct wl_surface *s) { puts("keyboard leave"); }
static void key(void *d, struct wl_keyboard *k, uint32_t serial, uint32_t ms, uint32_t code, uint32_t state) {
    assert(serial);
#ifdef AURORA_ACTIVATION_PROBE
    if(state && arm_activation){arm_activation=0;issue(serial);}
#endif
    printf("key %u %u\n", code, state);
}
static void mods(void *d, struct wl_keyboard *k, uint32_t s, uint32_t dep, uint32_t lat, uint32_t lock, uint32_t group) {}
static void enter_ptr(void *d, struct wl_pointer *p, uint32_t serial, struct wl_surface *s, wl_fixed_t x, wl_fixed_t y) {
    assert(serial && s);
    printf("enter %d %d\n", wl_fixed_to_int(x), wl_fixed_to_int(y));
}
static void leave_ptr(void *d, struct wl_pointer *p, uint32_t serial, struct wl_surface *s) {}
static void move_ptr(void *d, struct wl_pointer *p, uint32_t ms, wl_fixed_t x, wl_fixed_t y) {
    printf("motion %d %d\n", wl_fixed_to_int(x), wl_fixed_to_int(y));
}
static void button(void *d, struct wl_pointer *p, uint32_t serial, uint32_t ms, uint32_t btn, uint32_t state) {
    assert(serial);
    if (state) {
        press_serial = serial;
        if (request_drag == 1) xdg_toplevel_move(top,input_seat,serial);
        if (request_drag == 2) xdg_toplevel_resize(top,input_seat,serial,XDG_TOPLEVEL_RESIZE_EDGE_TOP_LEFT);
        request_drag = 0;
    }
    printf("button %u %u\n", btn, state);
}
static void axis(void *d, struct wl_pointer *p, uint32_t ms, uint32_t axis, wl_fixed_t value) {}
static const struct wl_pointer_listener ptr_listener = {enter_ptr, leave_ptr, move_ptr, button, axis};
static const struct wl_keyboard_listener key_listener = {keymap, enter_key, leave_key, key, mods};
static void caps(void *d, struct wl_seat *seat, uint32_t caps) {
    if (!keyboard && (caps & WL_SEAT_CAPABILITY_KEYBOARD)) {
        keyboard = wl_seat_get_keyboard(seat);
        wl_keyboard_add_listener(keyboard, &key_listener, NULL);
    }
    if (!pointer && (caps & WL_SEAT_CAPABILITY_POINTER)) {
        pointer = wl_seat_get_pointer(seat);
        wl_pointer_add_listener(pointer, &ptr_listener, NULL);
    }
}
static const struct wl_seat_listener seat_listener = {.capabilities=caps};

#include "outputs.h"
static void global(void *d, struct wl_registry *r, uint32_t name, const char *iface, uint32_t version) {
#ifdef AURORA_ACTIVATION_PROBE
    if(!strcmp(iface,"xdg_activation_v1")) activation=wl_registry_bind(r,name,&xdg_activation_v1_interface,1);
#endif
    if (!strcmp(iface, "wl_compositor")) compositor = wl_registry_bind(r, name, &wl_compositor_interface, 1);
    if (!strcmp(iface, "wl_seat")) {
        struct wl_seat *seat = wl_registry_bind(r, name, &wl_seat_interface, 1);
        input_seat=seat;
        wl_seat_add_listener(seat, &seat_listener, NULL);
    }
    if (!strcmp(iface,"wl_output")) output_global(r,name,version);
    if (!strcmp(iface, "wl_shm")) shm = wl_registry_bind(r, name, &wl_shm_interface, 1);
    if (!strcmp(iface, "xdg_wm_base")) shell = wl_registry_bind(r, name, &xdg_wm_base_interface, 3);
}
static void removed(void *d, struct wl_registry *r, uint32_t n) {}
static void ping(void *d, struct xdg_wm_base *s, uint32_t serial) { xdg_wm_base_pong(s, serial); }
static void configure(void *d, struct xdg_surface *s, uint32_t serial) {
    if (defer_ack) {deferred_serial=serial;puts("configure held before ack");return;}
    xdg_surface_ack_configure(s, serial);
    configured++;
    if (follow_size && width_hint>0 && height_hint>0) paint(surface,width_hint,height_hint,0);
}
static void size(void *d, struct xdg_toplevel *top, int32_t w, int32_t h, struct wl_array *states) {
    uint32_t *state;
    width_hint=w; height_hint=h;
    printf("configure %d %d\n",w,h);
    int active=0, full=0, max=0;
    wl_array_for_each(state, states) {
        active |= *state==XDG_TOPLEVEL_STATE_ACTIVATED;
        full |= *state==XDG_TOPLEVEL_STATE_FULLSCREEN;
        max |= *state==XDG_TOPLEVEL_STATE_MAXIMIZED;
    }
    printf("mode %d %d\n",full,max);
    puts(active ? "active" : "inactive");
}
static void closed(void *d, struct xdg_toplevel *top) { puts("close requested"); }
static void frame(void *d, struct wl_callback *cb, uint32_t ms) {
    wl_callback_destroy(cb);
    framed = 1;
    if (d!=surface) puts("popup frame");
}
static void dispatch(void) { assert(wl_display_dispatch(display) >= 0); }
static void initial(void) {
    configured = 0;
    wl_surface_commit(surface);
    while (!configured) dispatch();
}
static void released(void *d, struct wl_buffer *b) { wl_buffer_destroy(b); }
static const struct wl_buffer_listener buffer_events = {released};
static const struct wl_callback_listener frame_events = {frame};
static void paint(struct wl_surface *target, int width, int height, uint32_t color) {
    assert(width>0 && height>0 && width<=4096 && height<=4096);
    if (target==surface) {painted_w=width;painted_h=height;color=root_color;}
    int bytes = width * height * 4;
    int fd = memfd_create("aurora-pattern", MFD_CLOEXEC);
    assert(fd >= 0 && !ftruncate(fd, bytes));
    uint32_t *pixels = mmap(NULL, bytes, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    assert(pixels != MAP_FAILED);
    for (int y = 0; y < height; ++y)
        for (int x = 0; x < width; ++x)
            pixels[y * width + x] = color ? color : y < 48 ? 0xffde3172 : 0xff21b354;
    struct wl_shm_pool *pool = wl_shm_create_pool(shm, fd, bytes);
    struct wl_buffer *buf = wl_shm_pool_create_buffer(pool, 0, width, height, width*4, WL_SHM_FORMAT_XRGB8888);
    close(fd);
    munmap(pixels, bytes);
    wl_shm_pool_destroy(pool);
    framed = 0;
    wl_buffer_add_listener(buf,&buffer_events,NULL);
    if (target==surface) xdg_surface_set_window_geometry(root_xdg,0,0,width,height);
    wl_surface_attach(target, buf, 0, 0);
    wl_surface_damage(target, 0, 0, width, height);
    wl_callback_add_listener(wl_surface_frame(target), &frame_events, target);
    wl_surface_commit(target);
}
#include "popup-probe.h"
static void draw(int width) {
    paint(surface,width,96,0);
    if (root_color) follow_size=1;
    while (!framed) dispatch();
    puts("frame");
}
int main(void) {
    setbuf(stdout, NULL);
    const char *rgb=getenv("AURORA_TEST_RGB");
    if (rgb) root_color=0xff000000 | strtoul(rgb,NULL,16);
    display = wl_display_connect(NULL);
    assert(display);
    struct wl_registry *registry = wl_display_get_registry(display);
    wl_registry_add_listener(registry, &(const struct wl_registry_listener){global, removed}, NULL);
    assert(wl_display_roundtrip(display) >= 0 && compositor && shm && shell);
    xdg_wm_base_add_listener(shell, &(const struct xdg_wm_base_listener){ping}, NULL);
    surface = wl_compositor_create_surface(compositor);
    wl_surface_add_listener(surface,&members,NULL);
    struct xdg_surface *xdg = xdg_wm_base_get_xdg_surface(shell, surface);
    root_xdg=xdg;
    top = xdg_surface_get_toplevel(xdg);
    xdg_surface_add_listener(xdg, &(const struct xdg_surface_listener){configure}, NULL);
    xdg_toplevel_add_listener(top, &(const struct xdg_toplevel_listener){.configure=size,.close=closed}, NULL);
    assert(wl_display_roundtrip(display) >= 0 && configured == 0);
    initial();
    draw(128);
    for (;;) {
        /* Acknowledge activation changes even while the test driver is idle. */
        assert(wl_display_dispatch_pending(display) >= 0);
        assert(wl_display_flush(display) >= 0);
        struct pollfd fds[] = {{ wl_display_get_fd(display), POLLIN, 0 }, { STDIN_FILENO, POLLIN, 0 }};
        assert(poll(fds, 2, -1) > 0);
        if (fds[0].revents) dispatch();
        if (!fds[1].revents) continue;
        char cmd;
        if (read(STDIN_FILENO, &cmd, 1) != 1) break;
#ifdef AURORA_ACTIVATION_PROBE
        if(cmd=='T'){assert(activation);arm_activation=1;puts("armed activation");}
        if(cmd=='N'){assert(activation);issue(0);}
        if(cmd=='B'){assert(activation);redeem();}
#endif
        if (cmd == 'A') {defer_ack=1;puts("deferring ack");}
        if (cmd == 'Z' && deferred_serial) {xdg_surface_ack_configure(root_xdg,deferred_serial);defer_ack=0;deferred_serial=0;}
        if (cmd == 'L' || cmd == 'l') {xdg_toplevel_set_min_size(top,cmd=='L'?900:0,0);wl_surface_commit(surface);}
        if (cmd == 'H') {follow_size=0;puts("holding commits");}
        if (cmd == 'R') paint(surface,painted_w,painted_h,0);
        if (cmd == 'Y' && width_hint>0 && height_hint>0) {follow_size=1;paint(surface,width_hint,height_hint,0);}
        if (cmd == 'r') draw(224);
        if (cmd == 'u') {
            wl_surface_attach(surface, NULL, 0, 0);
            wl_surface_commit(surface);
            assert(wl_display_roundtrip(display) >= 0);
            puts("unmapped");
        }
        if (cmd == 'm') { initial(); draw(128); }
        if (cmd == 'o' || cmd == 'O') {
            if (cmd=='o') xdg_surface_set_window_geometry(root_xdg,6,4,120,88);
            else xdg_surface_set_window_geometry(root_xdg,0,0,128,96);
            wl_surface_commit(surface);
        }
        if (cmd == 'I') follow_size=1;
        if (cmd == 'a') {request_drag=1; puts("armed move");}
        if (cmd == 'b') {request_drag=2; puts("armed resize");}
        if (cmd == 'F') xdg_toplevel_set_fullscreen(top,NULL);
        if (cmd == 'f') xdg_toplevel_unset_fullscreen(top);
        if (cmd == 'M') xdg_toplevel_set_maximized(top);
        if (cmd == 'z') xdg_toplevel_unset_maximized(top);
        if (cmd == 'g' || cmd == 'p') popup_open(0,cmd=='g');
        if (cmd == 'v') {press_serial=0; popup_open(0,1);}
        if (cmd == 'n') popup_open(1,1);
        if (cmd == 't' || cmd=='e' || cmd=='S') {
            struct xdg_positioner *p=cmd=='t' ? position(0,80,26) : position(0,1278,795);
            if (cmd=='S') xdg_positioner_set_constraint_adjustment(p,XDG_POSITIONER_CONSTRAINT_ADJUSTMENT_RESIZE_X | XDG_POSITIONER_CONSTRAINT_ADJUSTMENT_RESIZE_Y);
            xdg_popup_reposition(pop[0].role,p,73);
            xdg_positioner_destroy(p);
        }
        if (cmd == 'd') popup_drop();
        if (cmd == 'X') {xdg_toplevel_destroy(top);top=NULL;}
        if (cmd == 'q') break;
    }
    /* Drain outstanding seat/configure events while their referenced proxies live. */
    assert(wl_display_roundtrip(display) >= 0);
    popup_drop();
    if (top) xdg_toplevel_destroy(top);
    xdg_surface_destroy(xdg);
    wl_surface_destroy(surface);
    assert(wl_display_roundtrip(display) >= 0);
    wl_display_disconnect(display);
}

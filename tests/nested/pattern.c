/* Native xdg-shell v1 protocol probe. The driver sequences quiescent frames via stdin. */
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
static int configured, framed;

static void global(void *d, struct wl_registry *r, uint32_t name, const char *iface, uint32_t version) {
    if (!strcmp(iface, "wl_compositor")) compositor = wl_registry_bind(r, name, &wl_compositor_interface, 1);
    if (!strcmp(iface, "wl_shm")) shm = wl_registry_bind(r, name, &wl_shm_interface, 1);
    if (!strcmp(iface, "xdg_wm_base")) shell = wl_registry_bind(r, name, &xdg_wm_base_interface, 1);
}
static void removed(void *d, struct wl_registry *r, uint32_t n) {}
static void ping(void *d, struct xdg_wm_base *s, uint32_t serial) { xdg_wm_base_pong(s, serial); }
static void configure(void *d, struct xdg_surface *s, uint32_t serial) {
    xdg_surface_ack_configure(s, serial);
    configured++;
}
static void size(void *d, struct xdg_toplevel *top, int32_t w, int32_t h, struct wl_array *states) {
    uint32_t *state;
    int active = 0;
    wl_array_for_each(state, states) active |= *state == XDG_TOPLEVEL_STATE_ACTIVATED;
    puts(active ? "active" : "inactive");
}
static void closed(void *d, struct xdg_toplevel *top) { puts("close requested"); }
static void frame(void *d, struct wl_callback *cb, uint32_t ms) {
    wl_callback_destroy(cb);
    framed = 1;
}
static void dispatch(void) { assert(wl_display_dispatch(display) >= 0); }
static void initial(void) {
    configured = 0;
    wl_surface_commit(surface);
    while (!configured) dispatch();
}
static void draw(int width) {
    int height = 96, bytes = width * height * 4;
    int fd = memfd_create("aurora-pattern", MFD_CLOEXEC);
    assert(fd >= 0 && !ftruncate(fd, bytes));
    uint32_t *pixels = mmap(NULL, bytes, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    assert(pixels != MAP_FAILED);
    for (int y = 0; y < height; ++y)
        for (int x = 0; x < width; ++x)
            pixels[y * width + x] = y < 48 ? 0xffde3172 : 0xff21b354;
    struct wl_shm_pool *pool = wl_shm_create_pool(shm, fd, bytes);
    struct wl_buffer *buf = wl_shm_pool_create_buffer(pool, 0, width, height, width*4, WL_SHM_FORMAT_XRGB8888);
    close(fd);
    munmap(pixels, bytes);
    wl_shm_pool_destroy(pool);
    framed = 0;
    wl_surface_attach(surface, buf, 0, 0);
    wl_surface_damage(surface, 0, 0, width, height);
    wl_callback_add_listener(wl_surface_frame(surface), &(const struct wl_callback_listener){frame}, NULL);
    wl_surface_commit(surface);
    while (!framed) dispatch();
    wl_buffer_destroy(buf);
    puts("frame");
}
int main(void) {
    setbuf(stdout, NULL);
    display = wl_display_connect(NULL);
    assert(display);
    struct wl_registry *registry = wl_display_get_registry(display);
    wl_registry_add_listener(registry, &(const struct wl_registry_listener){global, removed}, NULL);
    assert(wl_display_roundtrip(display) >= 0 && compositor && shm && shell);
    xdg_wm_base_add_listener(shell, &(const struct xdg_wm_base_listener){ping}, NULL);
    surface = wl_compositor_create_surface(compositor);
    struct xdg_surface *xdg = xdg_wm_base_get_xdg_surface(shell, surface);
    struct xdg_toplevel *top = xdg_surface_get_toplevel(xdg);
    xdg_surface_add_listener(xdg, &(const struct xdg_surface_listener){configure}, NULL);
    xdg_toplevel_add_listener(top, &(const struct xdg_toplevel_listener){.configure=size,.close=closed}, NULL);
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
        if (cmd == 'r') draw(224);
        if (cmd == 'u') {
            wl_surface_attach(surface, NULL, 0, 0);
            wl_surface_commit(surface);
            assert(wl_display_roundtrip(display) >= 0);
            puts("unmapped");
        }
        if (cmd == 'm') { initial(); draw(128); }
        if (cmd == 'q') break;
    }
    xdg_toplevel_destroy(top);
    xdg_surface_destroy(xdg);
    wl_surface_destroy(surface);
    assert(wl_display_roundtrip(display) >= 0);
    wl_display_disconnect(display);
}

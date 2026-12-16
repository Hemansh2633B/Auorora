/* Independent Flatpak client: public frontend only. No Aurora private APIs. */
#include <gio/gio.h>
#include <errno.h>
#include <stdio.h>
#include <string.h>

static const char payload[] = "Aurora portal fixture\n";
static GMainLoop *loop;
static gchar *expected;
static gboolean cancel;
static int status = 1;

static gboolean deadline(gpointer unused) {
    (void)unused;
    g_main_loop_quit(loop);
    return G_SOURCE_REMOVE;
}

static gboolean reads_fixture(const char *path) {
    char data[sizeof(payload)];
    FILE *file = fopen(path, "rb");
    if (!file) return FALSE;
    size_t n = fread(data, 1, sizeof(data), file);
    gboolean ok = !ferror(file) && n == sizeof(payload)-1 && !memcmp(data, payload, n);
    fclose(file);
    return ok;
}

static void response(GDBusConnection *bus, const gchar *sender, const gchar *path,
                     const gchar *iface, const gchar *signal, GVariant *args, gpointer unused) {
    (void)bus; (void)sender; (void)iface; (void)signal; (void)unused;
    if (g_strcmp0(expected, path)) return;
    guint code;
    g_autoptr(GVariant) fields = NULL;
    g_variant_get(args, "(u@a{sv})", &code, &fields);
    g_autoptr(GVariant) uris = g_variant_lookup_value(fields, "uris", G_VARIANT_TYPE("as"));
    if (cancel) status = code == 1 && (!uris || !g_variant_n_children(uris)) ? 0 : 1;
    else if (!code && uris && g_variant_n_children(uris) == 1) {
        const gchar *uri;
        g_variant_get_child(uris, 0, "&s", &uri);
        g_autoptr(GFile) f = g_file_new_for_uri(uri);
        g_autofree char *local = g_file_get_path(f);
        g_autofree char *root = g_build_filename(g_get_user_runtime_dir(), "doc", NULL);
        g_autoptr(GFile) mount = g_file_new_for_path(root);
        g_autofree char *relative = g_file_get_relative_path(mount, f);
        if (local && relative && reads_fixture(local)) {
            /* Only the automated host driver asks for the synthetic document ID. */
            if (g_getenv("AURORA_DENIED_PATH")) {
                g_autofree char *id = g_path_get_dirname(relative);
                g_print("document-id=%s\n", id);
            }
            status = 0;
        }
    }
    g_main_loop_quit(loop);
}

int main(int argc, char **argv) {
    if (argc < 2 || !g_file_test("/.flatpak-info", G_FILE_TEST_IS_REGULAR)) return 2;
    const char *host = g_getenv("AURORA_DENIED_PATH");
    if (host && g_file_test(host, G_FILE_TEST_EXISTS)) return 2;
    if (argc == 3 && (g_str_equal(argv[1], "granted") || g_str_equal(argv[1], "revoked"))) {
        const char *id = argv[2];
        if (!host || !*id || strlen(id) > 64 || strspn(id, "0123456789abcdef") != strlen(id)) return 2;
        g_autofree char *path = g_build_filename(g_get_user_runtime_dir(), "doc", id, "private-document.txt", NULL);
        if (g_str_equal(argv[1], "granted")) return reads_fixture(path) ? 0 : 1;
        FILE *file = fopen(path, "rb");
        if (!file) return errno == ENOENT || errno == EACCES ? 0 : 1;
        fclose(file);
        return 1;
    }
    if (argc != 2 || (!g_str_equal(argv[1], "cancel") && !g_str_equal(argv[1], "open"))) return 2;
    cancel = g_str_equal(argv[1], "cancel");
    g_autoptr(GDBusConnection) c = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, NULL);
    if (!c) return 1;
    const char *front = "org.freedesktop.portal.Desktop";
    loop = g_main_loop_new(NULL, FALSE);
    guint sub = g_dbus_connection_signal_subscribe(c, front, "org.freedesktop.portal.Request", "Response",
                                                  NULL, NULL, 0, response, NULL, NULL);
    GVariantBuilder opts;
    g_variant_builder_init(&opts, G_VARIANT_TYPE_VARDICT);
    g_variant_builder_add(&opts, "{sv}", "handle_token", g_variant_new_string("auroracompat"));
    g_autoptr(GVariant) r = g_dbus_connection_call_sync(c, front, "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.FileChooser", "OpenFile", g_variant_new("(ssa{sv})", "", "Aurora sandbox compatibility probe", &opts),
        G_VARIANT_TYPE("(o)"), 0, 5000, NULL, NULL);
    if (!r) { g_printerr("Public OpenFile unavailable\n"); return 1; }
    g_variant_get(r, "(o)", &expected);
    g_timeout_add_seconds(60, deadline, NULL);
    g_main_loop_run(loop);
    g_dbus_connection_signal_unsubscribe(c, sub);
    g_free(expected);
    g_main_loop_unref(loop);
    return status;
}

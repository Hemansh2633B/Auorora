/* Independent sandbox client: public frontend only. No Aurora private APIs. */
#include <gio/gio.h>
#include <string.h>
static GMainLoop *loop;
static gchar *expected;
static gboolean cancel;
static int status = 1;
static gboolean deadline(gpointer p) { (void)p; g_main_loop_quit(loop); return G_SOURCE_REMOVE; }
static void response(GDBusConnection *c, const gchar *sender,const gchar *path,const gchar *iface,const gchar *signal, GVariant *args,gpointer data) {
    (void)c;(void)sender;(void)iface;(void)signal;(void)data;
    if (g_strcmp0(expected,path)) return;
    guint code; GVariant *fields; g_variant_get(args,"(u@a{sv})",&code,&fields);
    GVariant *uris=g_variant_lookup_value(fields,"uris",G_VARIANT_TYPE("as"));
    if (cancel) status=(code==1 && (!uris || !g_variant_n_children(uris)))?0:1;
    else if (!code && uris && g_variant_n_children(uris)==1) {
        const gchar *uri; g_variant_get_child(uris,0,"&s",&uri);
        GFile *f=g_file_new_for_uri(uri);char *local=g_file_get_path(f);
        char *prefix=g_build_filename(g_get_user_runtime_dir(),"doc",NULL);
        if (local && g_str_has_prefix(local,prefix) && local[strlen(prefix)]=='/') {
            GFileInputStream *stream=g_file_read(f,NULL,NULL);char bytes[32]={0};gsize n=0;
            if(stream && g_input_stream_read_all(G_INPUT_STREAM(stream),bytes,sizeof(bytes),&n,NULL,NULL) && n==strlen("Aurora portal fixture\n") && !memcmp(bytes,"Aurora portal fixture\n",n)) status=0;
            g_clear_object(&stream);
        }
        g_free(prefix);g_free(local);g_object_unref(f);
    }
    g_clear_pointer(&uris,g_variant_unref);g_variant_unref(fields);g_main_loop_quit(loop);
}
int main(int argc,char **argv){
    if(argc!=2 || (!g_str_equal(argv[1],"cancel") && !g_str_equal(argv[1],"open")) || !g_file_test("/.flatpak-info",G_FILE_TEST_IS_REGULAR))return 2;
    const char *host=g_getenv("AURORA_DENIED_PATH");
    if(host && g_file_test(host,G_FILE_TEST_EXISTS)) return 2; /* direct path must be inaccessible */
    cancel=g_str_equal(argv[1],"cancel");GError *e=NULL;GDBusConnection *c=g_bus_get_sync(G_BUS_TYPE_SESSION,NULL,&e);if(!c)return 1;
    const char *front="org.freedesktop.portal.Desktop";loop=g_main_loop_new(NULL,FALSE);
    guint sub=g_dbus_connection_signal_subscribe(c,front,"org.freedesktop.portal.Request","Response",NULL,NULL,0,response,NULL,NULL);
    GVariantBuilder opts;g_variant_builder_init(&opts,G_VARIANT_TYPE_VARDICT);
    g_variant_builder_add(&opts,"{sv}","handle_token",g_variant_new_string("auroracompat"));
    GVariant *r=g_dbus_connection_call_sync(c,front,"/org/freedesktop/portal/desktop","org.freedesktop.portal.FileChooser","OpenFile",g_variant_new("(ssa{sv})","","Aurora sandbox compatibility probe",&opts),G_VARIANT_TYPE("(o)"),0,5000,NULL,&e);
    if(!r){g_printerr("Public OpenFile unavailable\n");return 1;}g_variant_get(r,"(o)",&expected);g_timeout_add_seconds(60,deadline,NULL);g_main_loop_run(loop);
    g_dbus_connection_signal_unsubscribe(c,sub);g_free(expected);g_variant_unref(r);g_object_unref(c);g_main_loop_unref(loop);return status;
}

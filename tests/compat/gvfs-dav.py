"""Drive the actual distro GVfs WebDAV backend against a read-only loopback origin."""
import http.server
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading


class DAV(http.server.BaseHTTPRequestHandler):
    listed = False

    def log_message(self, *_):
        pass

    def do_OPTIONS(self):
        self.send_response(200)
        self.send_header('DAV', '1')
        self.send_header('Allow', 'OPTIONS, PROPFIND')
        self.end_headers()

    def do_PROPFIND(self):
        if self.path != '/':
            self.send_error(404)
            return
        self.rfile.read(min(int(self.headers.get('Content-Length', 0)), 65536))
        children = [('/', '<D:collection/>')]
        if self.headers.get('Depth') != '0':
            DAV.listed = True
            children.append(('/fixture.txt', ''))
        body = ('<?xml version="1.0"?><D:multistatus xmlns:D="DAV:">' + ''.join(
            f'<D:response><D:href>{path}</D:href><D:propstat><D:prop><D:resourcetype>{kind}</D:resourcetype>'
            '<D:getcontentlength>0</D:getcontentlength></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>'
            for path, kind in children) + '</D:multistatus>').encode()
        self.send_response(207)
        self.send_header('Content-Type', 'application/xml; charset=utf-8')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


with tempfile.TemporaryDirectory() as tmp, http.server.ThreadingHTTPServer(('127.0.0.1', 0), DAV) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    runtime = Path(tmp, 'runtime')
    runtime.mkdir(mode=0o700)
    env = dict(os.environ, HOME=tmp, XDG_RUNTIME_DIR=str(runtime), XDG_CONFIG_HOME=tmp+'/config',
               XDG_DATA_HOME=tmp+'/data', XDG_CACHE_HOME=tmp+'/cache', GVFS_DISABLE_FUSE='1',
               AURORA_DAV_FIXTURE_PORT=str(server.server_port), no_proxy='127.0.0.1', NO_PROXY='127.0.0.1')
    for k in ('DBUS_SESSION_BUS_ADDRESS', 'GIO_USE_VFS', 'DISPLAY', 'WAYLAND_DISPLAY'):
        env.pop(k, None)
    subprocess.run(['dbus-run-session', '--', sys.argv[1], '--ignored', '--exact', 'resources::tests::loopback_dav'], env=env, check=True, timeout=40)
    assert DAV.listed, 'provider never enumerated the loopback origin'

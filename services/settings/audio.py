"""Event-driven mixer via PipeWire's pulse compatibility endpoint. Never opens a PCM stream."""
import asyncio
import contextlib
import json
import os
import shutil
import threading

from gi.repository import GLib, Gtk

ENV = dict(os.environ, LC_ALL='C', PULSE_NO_AUTOSPAWN='1')
KINDS = {'sinks': 'sink', 'sources': 'source', 'sink-inputs': 'sink-input', 'source-outputs': 'source-output'}


async def command(*args):
    proc = await asyncio.create_subprocess_exec('pactl', *args, stdout=asyncio.subprocess.PIPE,
                                                stderr=asyncio.subprocess.DEVNULL, env=ENV)
    try:
        async with asyncio.timeout(4):
            data = bytearray()
            while chunk := await proc.stdout.read(32768):
                data.extend(chunk)
                if len(data) > 2**21:
                    raise ValueError('Audio response too large')
            if await proc.wait():
                raise OSError('Audio server rejected the request')
            return bytes(data)
    finally:
        if proc.returncode is None:
            with contextlib.suppress(ProcessLookupError):
                proc.kill()
            # Drain the pipe after killing, even on overflow.
            await proc.communicate()


async def snapshot(compact=False):
    info = json.loads(await command('-f', 'json', 'info'))
    if 'pipewire' not in info['server_name'].lower():
        raise ValueError('Not a PipeWire session')
    rows = []
    for kind, single in KINDS.items():
        if compact and kind != "sinks":
            continue
        items = json.loads(await command('-f', 'json', 'list', kind))
        for item in items[:128]:
            props = item.get('properties', {})
            index = int(item['index'])
            if index < 0 or index > 2**32 - 1:
                continue
            name = item.get('name', '')
            volume = item.get('volume', {})
            values = [c.get('value') for c in volume.values() if isinstance(c, dict)]
            pct = round(sum(values) / len(values) * 100 / 65536) if values and all(type(v) is int for v in values) else None
            title = props.get('application.name') or item.get('description') or name or f'Stream {index}'
            rows.append((single, index, str(props.get('object.serial', '')), str(title)[:96], pct,
                         item.get('mute'), bool(name and name == info.get(f'default_{single}_name'))))
    return rows


class Mixer:
    def __init__(self, page):
        self.page = page
        self.render_id = 0
        self.closed = False
        self.loop = asyncio.new_event_loop()
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()

    def run(self):
        asyncio.set_event_loop(self.loop)
        self.changed = asyncio.Event()
        self.task = self.loop.create_task(self.monitor())
        try:
            self.loop.run_until_complete(self.task)
        except asyncio.CancelledError:
            pass
        finally:
            tasks = list(asyncio.all_tasks(self.loop))
            for task in tasks:
                task.cancel()
            self.loop.run_until_complete(asyncio.gather(*tasks, return_exceptions=True))
            self.loop.close()

    def close(self, *_):
        self.closed = True
        if self.thread.is_alive() and hasattr(self, 'task') and not self.loop.is_closed():
            self.loop.call_soon_threadsafe(self.task.cancel)

    async def monitor(self):
        if not shutil.which('pactl'):
            GLib.idle_add(self.render, None, 'Install the optional pactl client for PipeWire audio')
            return
        delay = 1
        while not self.closed:
            proc = None
            updates = None
            try:
                proc = await asyncio.create_subprocess_exec('pactl', 'subscribe', stdout=asyncio.subprocess.PIPE,
                                                           stderr=asyncio.subprocess.DEVNULL, env=ENV)
                async def listen():
                    while line := await proc.stdout.readline():
                        # Ignore client events from our own short-lived queries.
                        if any(b' on ' + k + b' ' in line for k in (b'sink', b'source', b'server', b'sink-input', b'source-output')):
                            self.changed.set()
                    self.changed.set()
                updates = asyncio.create_task(listen())
                self.changed.set()
                while not updates.done():
                    await self.changed.wait()
                    await asyncio.sleep(.15)
                    self.changed.clear()
                    if updates.done():
                        break
                    rows = await snapshot(compact=getattr(self, "compact", False))
                    GLib.idle_add(self.render, rows, None)
                    delay = 1
            except (OSError, TimeoutError, ValueError, TypeError, KeyError):
                pass
            finally:
                if updates:
                    updates.cancel()
                    await asyncio.gather(updates, return_exceptions=True)
                if proc and proc.returncode is None:
                    with contextlib.suppress(ProcessLookupError):
                        proc.kill()
                    await proc.communicate()
            GLib.idle_add(self.render, None, 'PipeWire audio unavailable')
            await asyncio.sleep(delay)
            delay = min(delay * 2, 30)

    def render(self, rows, message):
        if self.closed:
            return False
        self.render_id += 1
        for widget in self.page.get_children():
            widget.destroy()
        if not rows:
            self.page.add(Gtk.Label(label=message or 'No audio devices or streams', xalign=0))
        for kind, idx, serial, name, pct, mute, default in rows or []:
            self.page.add(Gtk.Label(label=f'{kind}: {name}' + (' · Default' if default else ''),
                                    wrap=True, xalign=0))
            bar = Gtk.Box(spacing=6)
            def action(label, verb, value, kind=kind, idx=idx, serial=serial, row=bar):
                b = Gtk.Button(label=label)
                # Ignore stale UI rows and refuse to act when the provider cannot identify the object.
                b.set_sensitive(bool(serial))
                def clicked(_, generation=self.render_id):
                    if generation != self.render_id or self.closed:
                        return
                    row.set_sensitive(False)
                    async def apply():
                        try:
                            if not any(r[:3] == (kind, idx, serial) for r in await snapshot()):
                                raise ValueError('Object removed')
                            await command(verb, str(idx), *value)
                        except (OSError, TimeoutError, ValueError, TypeError, KeyError):
                            GLib.idle_add(self.render, None, 'Audio object or server unavailable')
                        self.changed.set()
                    asyncio.run_coroutine_threadsafe(apply(), self.loop)
                b.connect('clicked', clicked)
                row.add(b)
            if pct is not None:
                bar.add(Gtk.Label(label=f'{pct}%'))
                for label, change in [('−', -5), ('+', 5)]:
                    action(label, f'set-{kind}-volume', [f'{max(0, min(100, pct + change))}%'])
            if type(mute) is bool:
                action('Unmute' if mute else 'Mute', f'set-{kind}-mute', ['0' if mute else '1'])
            if not default and kind in ('sink', 'source'):
                action('Make default', f'set-default-{kind}', [])
            self.page.add(bar)
        self.page.show_all()
        return False

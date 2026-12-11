"""Use Aurora's shared chrome tokens without replacing system accessibility themes."""
from pathlib import Path
import tomllib
import gi
gi.require_version('Gtk','3.0')
gi.require_version('Gdk','3.0')
from gi.repository import Gtk
from profile_client import Preferences

TOKENS = tomllib.loads(Path(__file__).with_name('design.toml').read_text())


def install_style(window):
    settings = Gtk.Settings.get_default()
    provider = Gtk.CssProvider()
    window.get_style_context().add_class('aurora-chrome')
    Gtk.StyleContext.add_provider_for_screen(window.get_screen(), provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
    def update(profile):
        shell = (profile or {}).get('shell', {})
        mode = shell.get('theme', 'dark')
        if 'highcontrast' in (settings.get_property('gtk-theme-name') or '').lower():
            provider.load_from_data(b'');return
        if mode == 'system':
            settings.reset_property('gtk-application-prefer-dark-theme')
        else:
            settings.set_property('gtk-application-prefer-dark-theme', mode=='dark')
        if shell.get('font_family'):
            settings.set_property('gtk-font-name',shell['font_family']+' 11')
        else:
            settings.reset_property('gtk-font-name')
        accent=shell.get('accent',0x85e0bd)
        css=f'.aurora-chrome button {{ border-radius: {TOKENS["radius"]}px; }} .aurora-chrome :focus {{ outline-color: #{accent:06x}; }}'
        if mode in ('light','dark'):
            panel,fg,_,_=TOKENS[mode]
            css+=f' .aurora-chrome {{ background-color: #{panel:06x}; color: #{fg:06x}; }}'
        provider.load_from_data(css.encode())
    update({})
    return Preferences(update)

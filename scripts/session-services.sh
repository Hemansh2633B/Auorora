# Sourced by Aurora supervisors only after their own Wayland display is ready.
# This is not an autostart directory or a command runner.
aurora_start_portal(){
  [[ -x /usr/libexec/aurora-portal && -x /usr/libexec/xdg-desktop-portal ]] || return 0
  command -v gdbus >/dev/null || return 0
  # Don't replace another login's portal or mutate its D-Bus activation environment.
  local owner
  owner=$(gdbus call --session --timeout 2 --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
    --method org.freedesktop.DBus.NameHasOwner org.freedesktop.portal.Desktop 2>/dev/null) || return 0
  if [[ $owner != '(false,)' ]]; then
    echo 'Retaining existing portal frontend; its desktop configuration is unchanged.' >&2
    return 0
  fi
  GDK_BACKEND=wayland GTK_USE_PORTAL=0 /usr/libexec/aurora-portal >"$1/portal.log" 2>&1 & portal=$!
  GDK_BACKEND=wayland /usr/libexec/xdg-desktop-portal >"$1/portal-frontend.log" 2>&1 & frontend=$!
}

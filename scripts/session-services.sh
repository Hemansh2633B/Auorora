# Sourced by Aurora supervisors only after their own Wayland display is ready.
# This is not an autostart directory or a command runner.
aurora_start_portal(){
  local backend=/usr/libexec/aurora-portal
  if [[ -x $here/../services/portal/aurora-portal ]]; then backend=$here/../services/portal/aurora-portal; fi
  [[ -x $backend && -x /usr/libexec/xdg-desktop-portal ]] || return 0
  command -v gdbus >/dev/null || return 0
  # Don't replace another login's portal or mutate its D-Bus activation environment.
  local owner
  owner=$(gdbus call --session --timeout 2 --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
    --method org.freedesktop.DBus.NameHasOwner org.freedesktop.portal.Desktop 2>/dev/null) || return 0
  if [[ $owner != '(false,)' ]]; then
    echo 'Retaining existing portal frontend; its desktop configuration is unchanged.' >&2
    return 0
  fi
  GDK_BACKEND=wayland GTK_USE_PORTAL=0 "$backend" >"$1/portal.log" 2>&1 & portal=$!
  if ! gdbus wait --session --timeout 5 org.freedesktop.impl.portal.desktop.aurora; then
    echo 'Aurora portal backend did not acquire its name; frontend not started.' >&2
    return 0
  fi
  GDK_BACKEND=wayland /usr/libexec/xdg-desktop-portal >"$1/portal-frontend.log" 2>&1 & frontend=$!
}

aurora_start_notifications(){
  local service=/usr/libexec/aurora-notifications
  if [[ -x $here/../services/notifications/aurora-notifications ]]; then service=$here/../services/notifications/aurora-notifications; fi
  [[ -x $service ]] || return 0
  GDK_BACKEND=wayland "$service" >"$1/notifications.log" 2>&1 & notify=$!
}

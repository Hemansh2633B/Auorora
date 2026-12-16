# Sourced by Aurora supervisors only after their own Wayland display is ready.
# This is not an autostart directory or a command runner.
# Choose once in the supervisor, not per shell, frame or display.
aurora_pick_wallpaper(){
  local dir=$1 path
  local -a pictures=()
  for path in "$dir"/aurora-{alpine,ember,polar}.png; do
    [[ -f $path && -r $path ]] && pictures+=("$path")
  done
  if (( ${#pictures[@]} )); then
    printf '%s' "${pictures[RANDOM % ${#pictures[@]}]}"
  fi
}
# Encode a pathname as D-Bus address bytes. LC_ALL=C is local.
aurora_bus_path(){
  local LC_ALL=C value=$1 i byte encoded out=
  for ((i=0;i<${#value};i++)); do
    byte=${value:i:1}
    case $byte in [a-zA-Z0-9/_.~-]) out+=$byte;;
      *) printf -v encoded '%%%02X' "'$byte"; out+=$encoded;;
    esac
  done
  printf '%s' "$out"
}
# A helper PID may outlive its job table entry or already have been reused.
# Signal only a *current direct child* of this Bash process. Never signal a
# session-wide process group or an application started by another owner.
aurora_owns_child(){
  local pid=$1 key value rest
  [[ $pid =~ ^[1-9][0-9]*$ && -r /proc/$pid/status ]] || return 1
  while read -r key value rest; do
    if [[ $key == PPid: ]]; then [[ $value == "$BASHPID" ]]; return; fi
  done <"/proc/$pid/status"
  return 1
}
aurora_stop_children(){
  local p i live grace=$1; shift
  for p in "$@"; do
    if aurora_owns_child "$p"; then kill -TERM "$p" 2>/dev/null || :; fi
  done
  for ((i=0;i<grace;i++)); do
    live=0
    for p in "$@"; do if aurora_owns_child "$p"; then live=1; break; fi; done
    ((live)) || break
    sleep .05
  done
  for p in "$@"; do
    if aurora_owns_child "$p"; then
      printf 'Escalating shutdown of unresponsive child pid=%s\n' "$p" >&2
      kill -KILL "$p" 2>/dev/null || :
    fi
    if [[ -n $p ]]; then wait "$p" 2>/dev/null || :; fi
  done
}
# Append-only, private lifecycle evidence; no method arguments, profile or clipboard data.
aurora_stage(){ printf 'service=%s state=%s %s\n' "$2" "$3" "${4:-}" >>"$1/services.log"; }
aurora_start_portal(){
  local backend=/usr/libexec/aurora-portal
  if [[ -f $here/../Cargo.toml ]]; then backend=$bin/aurora-portal; fi
  [[ -x $backend && -x /usr/libexec/xdg-desktop-portal ]] || { aurora_stage "$1" portal not-installed; return 0; }
  command -v gdbus >/dev/null || { aurora_stage "$1" portal failed missing-gdbus; return 0; }
  # Don't replace another login's portal or mutate its D-Bus activation environment.
  local owner
  owner=$(gdbus call --session --timeout 2 --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
    --method org.freedesktop.DBus.NameHasOwner org.freedesktop.portal.Desktop 2>/dev/null) || return 0
  if [[ $owner != '(false,)' ]]; then
    aurora_stage "$1" portal not-requested existing-owner
    echo 'Retaining existing portal frontend; its desktop configuration is unchanged.' >&2
    return 0
  fi
  aurora_stage "$1" portal starting
  GDK_BACKEND=wayland GTK_USE_PORTAL=0 "$backend" >"$1/portal.log" 2>&1 & portal=$!
  if ! gdbus wait --session --timeout 5 org.freedesktop.impl.portal.desktop.aurora ||
     ! gdbus call --session --timeout 2 --dest org.freedesktop.impl.portal.desktop.aurora --object-path /org/freedesktop/portal/desktop --method org.freedesktop.impl.portal.Settings.Read org.freedesktop.appearance color-scheme >/dev/null; then
    aurora_stage "$1" portal failed backend-readiness
    echo 'Aurora portal backend did not answer Settings.Read; frontend not started.' >&2
    return 0
  fi
  aurora_stage "$1" portal ready backend-settings
  GDK_BACKEND=wayland /usr/libexec/xdg-desktop-portal >"$1/portal-frontend.log" 2>&1 & frontend=$!
}

aurora_start_notifications(){
  local service=/usr/libexec/aurora-notifications
  if [[ -f $here/../Cargo.toml ]]; then service=$bin/aurora-notifications; fi
  [[ -x $service ]] || { aurora_stage "$1" notifications not-installed; return 0; }
  # A normal login can already have a notification daemon. Never displace it.
  local name=org.freedesktop.Notifications bus=org.freedesktop.DBus
  local query=(gdbus call --session --timeout 2 --dest "$bus" --object-path /org/freedesktop/DBus)
  [[ $("${query[@]}" --method "$bus.NameHasOwner" "$name") == '(false,)' ]] || { aurora_stage "$1" notifications not-requested existing-owner-or-bus-unavailable; return 0; }
  (
    child=
    trap 'trap - TERM INT HUP; aurora_stop_children 30 "$child"; exit 0' TERM INT HUP
    for attempt in 1 2 3 4; do
      if (( attempt == 1 )); then aurora_stage "$1" notifications starting; else aurora_stage "$1" notifications restarting "attempt=$attempt"; fi
      GDK_BACKEND=wayland "$service" & child=$!
      ready=0
      for ((i=0;i<100;i++)); do
        kill -0 "$child" 2>/dev/null || break
        if [[ $("${query[@]}" --method "$bus.GetConnectionUnixProcessID" "$name" 2>/dev/null) == "(uint32 $child,)" ]]; then
          if gdbus call --session --timeout 2 --dest "$name" --object-path /org/freedesktop/Notifications --method "$name.GetServerInformation" >/dev/null; then ready=1; fi
          break
        fi
        sleep .1
      done
      printf 'notification attempt=%d child=%d ready=%d\n' "$attempt" "$child" "$ready"
      if (( ready )); then aurora_stage "$1" notifications ready "pid=$child"; fi
      if (( ! ready )); then aurora_stop_children 30 "$child"; fi
      rc=0; wait "$child" || rc=$?; child=
      printf 'notification attempt=%d exit=%d\n' "$attempt" "$rc" >&2
      if (( ready && rc == 0 )); then aurora_stage "$1" notifications stopped "exit=$rc"; break; fi # intentional daemon exit
      aurora_stage "$1" notifications failed "exit=$rc"
      [[ $("${query[@]}" --method "$bus.NameHasOwner" "$name") == '(false,)' ]] || break
      sleep .3
    done
  ) >>"$1/notifications.log" 2>&1 & notify=$!
}

# Preserve administrator/session order. Append only documented export roots,
# not package stores, mount points or arbitrary AppImage download directories.
aurora_application_exports() {
  local dirs=${XDG_DATA_DIRS:-/usr/local/share:/usr/share} d
  for d in "${XDG_DATA_HOME:-$HOME/.local/share}/flatpak/exports/share" /var/lib/flatpak/exports/share /var/lib/snapd/desktop; do
    if [[ $d = /* && -d $d/applications && :$dirs: != *":$d:"* ]]; then dirs+=":$d"; fi
  done
  export XDG_DATA_DIRS="$dirs"
}

# Sourced by Aurora supervisors only after their own Wayland display is ready.
# This is not an autostart directory or a command runner.
# Choose once in the supervisor, not per shell, frame or display.
aurora_pick_wallpaper(){
  local dir=$1 path
  local -a pictures=()
  for path in "$dir"/*.{jpg,jpeg,png}; do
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
aurora_start_portal(){
  local backend=/usr/libexec/aurora-portal
  if [[ -f $here/../Cargo.toml ]]; then backend=$bin/aurora-portal; fi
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
  if [[ -f $here/../Cargo.toml ]]; then service=$bin/aurora-notifications; fi
  [[ -x $service ]] || return 0
  # A normal login can already have a notification daemon. Never displace it.
  local name=org.freedesktop.Notifications bus=org.freedesktop.DBus
  local query=(gdbus call --session --timeout 2 --dest "$bus" --object-path /org/freedesktop/DBus)
  [[ $("${query[@]}" --method "$bus.NameHasOwner" "$name") == '(false,)' ]] || return 0
  (
    child=
    trap 'trap - TERM INT HUP; if [[ -n $child ]]; then kill -TERM "$child" 2>/dev/null || :; wait "$child" || :; fi; exit 0' TERM INT HUP
    for attempt in 1 2 3 4; do
      GDK_BACKEND=wayland "$service" & child=$!
      ready=0
      for ((i=0;i<100;i++)); do
        kill -0 "$child" 2>/dev/null || break
        if [[ $("${query[@]}" --method "$bus.GetConnectionUnixProcessID" "$name" 2>/dev/null) == "(uint32 $child,)" ]]; then ready=1; break; fi
        sleep .1
      done
      printf 'notification attempt=%d child=%d ready=%d\n' "$attempt" "$child" "$ready"
      if (( ! ready )); then kill -TERM "$child" 2>/dev/null || :; fi
      rc=0; wait "$child" || rc=$?; child=
      printf 'notification attempt=%d exit=%d\n' "$attempt" "$rc" >&2
      if (( ready && rc == 0 )); then break; fi # intentional daemon exit
      [[ $("${query[@]}" --method "$bus.NameHasOwner" "$name") == '(false,)' ]] || break
      sleep .3
    done
  ) >>"$1/notifications.log" 2>&1 & notify=$!
}

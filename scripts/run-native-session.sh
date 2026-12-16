#!/usr/bin/env bash
# Native seat supervisor. Keep the login runtime (D-Bus, audio, portals) intact.
set -euo pipefail
fail(){ echo "aurora-native-session: $*" >&2; exit 1; }
(( EUID != 0 )) || fail 'refusing root'
[[ -z ${WAYLAND_DISPLAY:-} && -z ${DISPLAY:-} && -z ${SSH_CONNECTION:-} ]] || fail 'start on a local VT or from an experimental display-manager session, not inside another desktop or SSH'
runtime=${XDG_RUNTIME_DIR:?missing login runtime directory}
[[ $runtime == /* && ! -L $runtime && -d $runtime && $(stat -Lc '%u:%a' -- "$runtime") == "$EUID:700" ]] || fail 'login runtime must be an owned 0700 directory'
if [[ -n ${XDG_SESSION_ID:-} ]] && command -v loginctl >/dev/null && loginctl show-session "$XDG_SESSION_ID" >/dev/null 2>&1; then
  [[ $(loginctl show-session "$XDG_SESSION_ID" -p Remote --value) == no && $(loginctl show-session "$XDG_SESSION_ID" -p Active --value) == yes ]] || fail 'logind session must be local and active'
else
  vt=$(tty 2>/dev/null || :); [[ $vt =~ ^/dev/tty[0-9]+$ ]] || fail 'no active local login session or Linux virtual terminal'
fi
args=(); if (( $# )); then [[ $# == 2 && $1 == --config ]] || fail 'usage: aurora-native-session [--config FILE]'; args=(--config "$(realpath -- "$2")"); fi
here=$(cd "$(dirname "$0")" && pwd)
if [[ -f $here/../crates/aurora-compositor/Cargo.toml ]]; then
  target=${CARGO_TARGET_DIR:-target}; [[ $target == /* ]] || target=$here/../$target
  bin=$(realpath -m -- "$target/debug")
  (cd "$here/.." && cargo build --locked -p aurora-core --bin aurora-session-info)
else bin=$here; fi
case ${AURORA_GTK_SHELL-} in
  1) shell_program=aurora-gtk-shell;; 0) shell_program=aurora-shell;;
  '') shell_program=$("$bin/aurora-session-info" --shell-program "${args[@]}");;
  *) echo 'AURORA_GTK_SHELL must be 0 or 1' >&2; exit 2;;
esac
[[ $shell_program == aurora-gtk-shell || $shell_program == aurora-shell ]] || exit 1
if [[ -f $here/../crates/aurora-compositor/Cargo.toml ]]; then
  (cd "$here/.." && cargo build --locked --features aurora-compositor/native -p aurora-compositor -p "$shell_program" -p aurora-xwayland -p aurora-system-services -p aurora-settings -p aurora-config-service -p aurora-shell-common -p aurora-terminal --bins)
fi
if [[ -f $here/session-services.sh ]]; then
  source "$here/session-services.sh"
  wallpapers=$here/../wallpapers
else
  source /usr/libexec/aurora-session-services.sh
  wallpapers=/usr/share/aurora/wallpapers
fi
wallpaper=$(aurora_pick_wallpaper "$wallpapers")
umask 077
logs=$(mktemp -d -- "$runtime/aurora-session.XXXXXXXX"); comp= shell= sampler= notify= agent= welcome= portal= frontend= configd= startup=
cleanup(){
  trap - EXIT TERM INT HUP
  # Give the notification supervisor time to reap its own daemon before
  # considering escalation of that supervisor. Stop the Wayland server last.
  aurora_stop_children 65 "$startup"
  aurora_stop_children 30 "$welcome" "$sampler" "$frontend" "$portal" "$agent" "$shell"
  aurora_stop_children 100 "$notify"
  aurora_stop_children 30 "$configd"
  aurora_stop_children 30 "$comp"
  if [[ -n ${AURORA_NATIVE_LOG_DIR:-} && -n ${socket:-} ]]; then
    if [[ ! -e $runtime/$socket && ! -e $runtime/aurora-control-$socket ]]; then
      printf 'owned sockets removed\n' >"$logs/cleanup.log"
    fi
  fi
  if [[ -n ${AURORA_NATIVE_LOG_DIR:-} ]]; then mkdir -p -- "$AURORA_NATIVE_LOG_DIR"; cp -- "$logs/"*.log "$AURORA_NATIVE_LOG_DIR/"; fi
  rm -rf -- "$logs"
}
trap cleanup EXIT; trap 'exit 143' TERM; trap 'exit 130' INT; trap 'exit 129' HUP
export XDG_CURRENT_DESKTOP=Aurora:X-Aurora XDG_SESSION_TYPE=wayland XDG_SESSION_DESKTOP=Aurora AURORA_SESSION_STATE="$logs"
"$bin/aurora-sessionctl" autostart begin-login || echo "No login clock marker; retaining conservative duplicate suppression." >&2
unset WAYLAND_SOCKET
printf 'Aurora native session logs: %s\n' "$logs" >&2
"$bin/aurora-compositor" --backend drm "${args[@]}" >"$logs/compositor.log" 2>&1 & comp=$!
if [[ -n ${AURORA_NATIVE_LOG_DIR:-} && -f $here/../crates/aurora-compositor/Cargo.toml && -x $here/sample-native-resources.py ]]; then
  "$here/sample-native-resources.py" "$$" "$comp" >"$logs/resources.log" & sampler=$!
fi
# Trust only our own child's readiness record (issued after first KMS completion).
socket=
for ((i=0;i<300;i++)); do
  socket=$(sed -n 's/^AURORA_READY=\(wayland-[0-9][0-9]*\)$/\1/p' "$logs/compositor.log" | head -1)
  [[ -n $socket && -S $runtime/$socket && -S $runtime/aurora-control-$socket ]] && break
  kill -0 "$comp" 2>/dev/null || { cat "$logs/compositor.log" >&2; fail 'native backend exited before readiness'; }
  sleep .1
done
[[ -n $socket && -S $runtime/$socket && -S $runtime/aurora-control-$socket ]] || fail 'timed out acquiring seat/output; inspect compositor.log'
aurora_application_exports
export WAYLAND_DISPLAY=$socket
if [[ -f $here/../crates/aurora-compositor/Cargo.toml ]]; then
  source "$here/checkout-controls.sh"
  aurora_checkout_controls "$here/.." "$bin" "$logs"
  aurora_checkout_profile "$bin" "$logs" || echo 'Settings profile service unavailable; check the login session bus and configd.log.' >&2
fi
aurora_start_portal "$logs"
# Optional UI service; do not replace an existing bus owner or start on the host preview bus.
# Reuse a distribution-provided *unprivileged* polkit authentication agent.
# An existing session agent retains ownership; never replace it or collect secrets here.
if [[ -x /usr/libexec/polkit-gnome-authentication-agent-1 ]]; then
  GDK_BACKEND=wayland /usr/libexec/polkit-gnome-authentication-agent-1 >/dev/null 2>&1 & agent=$!
fi
aurora_start_notifications "$logs"
for ((i=0;i<4;i++)); do
  AURORA_SNI_SESSION=1 GDK_BACKEND=wayland AURORA_WALLPAPER="$wallpaper" "$bin/$shell_program" "${args[@]}" >>"$logs/shell.log" 2>&1 & shell=$!
  if (( i == 0 )); then
    # One worker belongs to this supervisor, not to any particular shell PID.
    # Keep other sessions' activation environments untouched if externally owned.
    (for ((poll=0;poll<200;poll++)); do
       if [[ -f $logs/shell.ready ]]; then
         xdir=$runtime/aurora-x11-$socket
         if [[ -f $xdir/display && -f $xdir/authority ]]; then
           n=$(head -c6 -- "$xdir/display")
           if [[ $n =~ ^[0-9]{3,4}$ ]] && (( 10#$n >= 200 && 10#$n < 4000 )); then export DISPLAY=:$n XAUTHORITY=$xdir/authority; fi
         fi
         exec "$bin/aurora-sessionctl" autostart supervise
       fi
       sleep .05
     done; echo 'No shell framebuffer readiness; login startup skipped.' >&2) </dev/null >"$logs/autostart.log" 2>&1 & startup=$!
  fi
  if (( i == 0 )) && [[ -x $bin/aurora-welcome ]]; then
    GDK_BACKEND=wayland "$bin/aurora-welcome" --first-run >>"$logs/welcome.log" 2>&1 & welcome=$!
  fi
  rc=0; wait -n -p exited "$comp" "$shell" || rc=$?
  if [[ ${exited:-} == "$comp" ]]; then comp=; exit "$rc"; fi
  aurora_stage "$logs" shell failed "pid=$shell exit=$rc"
  shell=; if (( i < 3 )); then sleep "0.$((2 << i))"; fi
done
echo 'Shell restart limit reached; retaining native clients' >&2
rc=0; wait "$comp" || rc=$?; comp=; exit "$rc"

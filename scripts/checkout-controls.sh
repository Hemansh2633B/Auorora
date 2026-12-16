# Checkout supervisors only. Stage launchers under the supervisor-owned runtime;
# never install into the user's applications directory or change a host bus.
aurora_stage_checkout_terminal(){
  local root=$1 bin=$2 work=$3
  [[ -x $bin/aurora-terminal ]] || { echo 'Aurora Terminal was not built for this checkout.' >&2; return 1; }
  mkdir -p -- "$work/bin" "$work/share/applications" "$work/share/icons/hicolor/scalable/apps"
  ln -s -- "$bin/aurora-terminal" "$work/bin/aurora-terminal"
  cp -- "$root/crates/aurora-terminal/org.aurora.Terminal.desktop" "$work/share/applications/"
  cp -- "$root/icons/hicolor/scalable/apps/org.aurora.Terminal.svg" "$work/share/icons/hicolor/scalable/apps/"
}
aurora_checkout_controls(){
  local root=$1 bin=$2 work=$3
  aurora_stage_checkout_terminal "$root" "$bin" "$work"
  ln -s -- "$bin/aurora-settings" "$work/bin/aurora-settings"
  ln -s -- "$bin/aurora-session-info" "$work/bin/aurora-session-info"
  cp -- "$root/services/settings/aurora-settings.desktop" "$work/share/applications/"
  cp -- "$root/icons/hicolor/scalable/apps/org.aurora.Settings.svg" "$work/share/icons/hicolor/scalable/apps/"
  export PATH="$work/bin:$PATH" XDG_DATA_DIRS="$work/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
  export AURORA_NATIVE_CHECKOUT=1
}

aurora_checkout_profile(){
  local bin=$1 work=$2 owned
  # A live user bus will not read activation files staged for a new process.
  # Keep its owner if present. Otherwise start our non-queueing configd as a
  # direct child on that bus, without publishing paths in the login manager.
  owned=$(gdbus call --session --timeout 2 --dest org.freedesktop.DBus \
    --object-path /org/freedesktop/DBus --method org.freedesktop.DBus.NameHasOwner org.aurora.Settings1) || return 1
  if [[ $owned == '(false,)' ]]; then
    "$bin/aurora-configd" >"$work/configd.log" 2>&1 & configd=$!
  fi
  gdbus wait --session --timeout 4 org.aurora.Settings1
}

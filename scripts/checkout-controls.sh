# Sourced only by the checkout's native supervisor. The installed session uses
# RPM-owned launchers and normal D-Bus activation, never this overlay.
aurora_checkout_controls(){
  local root=$1 bin=$2 work=$3
  mkdir -p -- "$work/bin" "$work/share/applications" "$work/share/icons/hicolor/scalable/apps"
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

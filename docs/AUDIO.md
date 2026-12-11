# Audio control

Aurora Settings uses `pactl` against **pipewire-pulse**, PipeWire's supported PulseAudio compatibility service. WirePlumber stays responsible for routing and device policy. No mixer daemon or sound server is started by Aurora. `pactl` is optional. JSON snapshots identify the default sink/source, available inputs/outputs, application playback and recording streams, per-channel levels and mute state. Actions are clamped to 0–100%; the UI checks the current object serial before submitting a change. No audio samples or recording permission are requested.

A background asyncio worker subscribes to server/device/stream changes; GTK only receives completed snapshots. Changes coalesce; the client ignores its own transient client events. Missing service or unexpected responses clear stale rows; reconnection uses backoff. This is not a raw PipeWire graph editor. Devices without object identity cannot be modified. There is no shell volume indicator yet.

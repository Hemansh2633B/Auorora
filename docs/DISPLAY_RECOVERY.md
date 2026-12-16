# Display preview recovery

Use the display-editor shortcut (default Super+Shift+D); the editor has an inherited private fd, not a shared settings or shell mode-setting endpoint. One connector per preview. A proposal must match the last inventory, name, available mode and allowed transform/scale. Native placements use the topology validator and cannot disable the last expected output. Confirm only after all active heads have flipped and the requested connector state and output set agree. Winit previews scale within a fixed logical canvas, not a physical timing change.

Keep/Revert refer to a preview sequence. An old confirmation cannot confirm a newer preview. Timeout (15 seconds), killed editor (Linux pidfd), seat loss and native rescan cancel previews. Card acquisition/flip failures during preview request restoration of the previous session configuration. The saved profile is not modified. If pidfd setup fails, the editor is not enabled. There is no atomic multi-connector proposal or guarantee of recovery from a kernel/driver failure.

Physical test: save work, have a second login VT ready, change only scale, do **not** Keep, observe the actual display and input return. Stop on black screen or missing input. From the recovery login, terminate just your compositor with TERM; don't change device permissions. See [hardware validation](HARDWARE_VALIDATION.md). Returning to an enumerated mode is not by itself proof of readable pixels.

## 0.5 development

**0.5 staged update:** the single-connector limitation above describes 0.4. [Batch previews on Winit](MULTI_OUTPUT_TRANSACTIONS.md) keep one prior layout and transaction; the native per-CRTC backend rejects complete batch requests without applying any head.

**0.8 development:** the native editor now requires `batch` even for one connector. Stage explicit timings, integer scale, transform and placement on each row; select the enabled primary, Preview, then Keep only after all scene frames are acknowledged. A stale list needs a fresh inventory. No kept file is applied automatically. See [transactions](MULTI_OUTPUT_TRANSACTIONS.md) and [limits](KNOWN_LIMITATIONS.md).

Inside a native session, `aurora-session-info --compositor-only` reports the selected card basename, acquisition epoch, published layout counter, pending CRTCs and last failure category. Connector rows show route and up to eight advertised timings per connector (refresh in mHz); the total mode count may be larger. A pending flip is not a frame observed on the monitor. If the previous card disappears mid-rollback, the editor receives a failure rather than a success on an identically named replacement connector. Record the diagnostics and what was visible; keep the fallback desktop.

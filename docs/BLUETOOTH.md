# Bluetooth

The optional BlueZ service is observed at its system-bus ObjectManager. Settings shows adapter names and power, discovery and known devices; pairing, connect/disconnect and confirmed removal target the displayed unique service owner, not a cache of object paths from an earlier daemon. Pairing uses BlueZ and an existing system pairing agent; the initial Pair confirmation in Settings is **not** a passkey agent. No pairing secrets are collected or logged. Aurora does not yet supply its own interactive Agent1.

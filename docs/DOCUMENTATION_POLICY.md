# Documentation is part of the change

| When a patch changes… | Update in the same PR |
|---|---|
| A visible operation, label or default | Its user guide and example; test the documented path. |
| Process ownership, protocol or authority | [Architecture](ARCHITECTURE.md) and the affected security/IPC guide. |
| A fixture or test boundary | [Qualification](QUALIFICATION_0.9.md): what the oracle observes, and what it cannot establish. |
| Packages, paths or dependencies | [Fedora installation](FEDORA_INSTALLATION.md) and the installed-payload test. |
| Availability or failure behavior | [Status](IMPLEMENTATION_STATUS.md) and [limitations](KNOWN_LIMITATIONS.md). |
| Shortcuts or hardware keys | [Shortcut reference](KEYBOARD_SHORTCUTS.md) and diagnostics. |
| An application or icon | [Catalogue](APPLICATIONS.md), [icons](../icons/README.md), documentation index and README overview where applicable. |

Pin every candidate to its full commit SHA. Link the run/job for **that revision**. Preserve historical numbers with their original workloads; do not transfer a pass from a PR to its merge or from a software fixture to physical hardware. A hardware claim needs a real device, operator, expected outcome and observed result. Before review, follow [local verification](DEVELOPMENT.md#verify-a-change) and check the guide, installation requirements, limitation and evidence **together**.

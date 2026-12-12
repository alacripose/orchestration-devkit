# T-CLONE-0001: a clone writes inside its own tree

This ticket travels with the snapshot. A clone owner can write, prove a write and commit inside the tree they cloned. The act resolves each root from the door that runs in that tree.

| Clause 17 | Value |
|---|---|
| Project | `orchestration-devkit` |
| Authorized roots | `.` |
| Permitted tools | `read`, `list`, `search`, `write`, `prove-write`, `remove`, `commit`, `keygen`, `drift`, `verify`, `selftest`, `hash`, `envelope` |
| Evidence | the marker emitted from this tree, and the receipt of every act |

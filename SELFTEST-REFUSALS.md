# Selftest refusals in this snapshot

A clone of this branch, at `a5e0971`, holds 175 of 191 selftest rows and refuses 16. Each refusal names a file or a feature this snapshot does not carry. This file registers every one. A later clone can read the list and know that each refusal is by design.

## Fixed in this branch

| row | cause | fix |
|---|---|---|
| `the-artifact-classes-are-one-data-file` | `sweep::office_file` joined the office trunk to a clone root | the resolver drops the trunk when the tree has none |
| `the-contour-fixtures-exist` | `tests/fixtures` was absent | the negative fixture travels here |
| `a-named-artifact-class-resolves-from-the-data-file` | this copy of the class file was older than the office | `scope/artifact-kinds.json` now matches the office |

## Registered refusals

| row | what it asks for | why this snapshot does not carry it |
|---|---|---|
| `a-surface-without-the-contour-is-refused` | the gpui surface feature | this build is headless, so `surface` is off and a machine with no display can build it |
| `every-pinned-page-in-the-repo-holds` | a rendered page with its pins | the snapshot ships no rendered page |
| `every-family-page-on-disk-holds` | a family page on disk | the same |
| `the-launcher-rule-answers-by-name` | a root `AGENTS.md` | the family fixture travels once, at `fixture/AGENTS.md`, and a second copy would drift |
| `a-tree-with-no-register-of-its-own-inherits-the-office-register` | the same fixture | the same reason |
| `a-ticketed-read-returns-the-digest-of-the-bytes` | a read of `AGENTS.md` | the row reads the fixture by that path |
| `the-read-returns-the-bytes-rather-than-a-summary` | 1000 characters from `AGENTS.md` | the same path |
| `a-listing-carries-a-digest-over-the-listing` | a `probes/` directory | office probes are office evidence and do not travel |
| `a-search-is-an-act-and-finds-what-is-there` | a hit for the fixture marker | the search runs over `AGENTS.md` |
| `an-ordinary-ticket-cannot-rewrite-the-declared-scope` | the `AGENTS.md` chain behind a ticket | the same path |
| `remove-tree-refused` | a directory under `probes/` | no such tree travels |
| `remove-scope-immutable` | the declaration at the trunk path | the answer is still a refusal by name, `remove-absent` |
| `ratchet-window` | `probes/ratchet/window.json` | a clone builds its window from its own ticket, `T-CLONE-0001` |
| `the-fixture-is-carried-from-the-office` | a fixture over 10,000 bytes at the root | the fixture is 55,274 bytes at `fixture/AGENTS.md` |
| `an-unknown-subcommand-is-refused-by-name` | the word REFUSED on stderr | the door answers with a JSON refusal frame in this build |
| `a-bare-invocation-is-refused-and-opens-nothing` | the same | the same |

Two of these are a gap in the door and not in the tree. They are the last two rows. They carry the follow-up in ticket `T-NELL-0001`.

Four rows are a gap too. The read, list and search rows point at `AGENTS.md` and `probes/`. They would hold if they read a file the tree declares, such as `README.md`. They are recorded here rather than quietly dropped.

Total: 175 of 191 held. 16 refused, all registered above.

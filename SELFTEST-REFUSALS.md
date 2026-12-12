# Selftest refusals in this snapshot

A clone of this branch, at `3c523da`, holds every selftest row whose files it carries. Ten rows refuse, and each names a file or a feature this snapshot does not carry. This file registers every one, so a later clone knows each refusal is by design.

## Fixed in this branch

| row | cause | fix |
|---|---|---|
| `the-artifact-classes-are-one-data-file` | `sweep::office_file` joined the office trunk to a clone root | the resolver drops the trunk when the tree has none |
| `the-contour-fixtures-exist` | `tests/fixtures` was absent | the negative fixture travels here |
| `a-named-artifact-class-resolves-from-the-data-file` | this copy of the class file was older than the office | `scope/artifact-kinds.json` now matches the office |
| `an-unknown-subcommand-is-refused-by-name` | the marker gate printed a JSON frame and no word | an unknown word answers before the gate, so it prints `REFUSED unknown-subcommand: …` |
| `a-bare-invocation-is-refused-and-opens-nothing` | the same | the same |
| `a-ticketed-read-returns-the-digest-of-the-bytes` | the row read `AGENTS.md`, which a clone does not carry | the row reads `README.md` |
| `the-read-returns-the-bytes-rather-than-a-summary` | the same path | the same |
| `a-listing-carries-a-digest-over-the-listing` | the row listed `probes/`, which does not travel | the row lists `src/` |
| `a-search-is-an-act-and-finds-what-is-there` | the row searched `AGENTS.md` | the row searches `README.md` |

Every refusal that reaches a caller now prints `REFUSED <code>: <detail>` in its own word, before any frame it carries.

## Registered refusals

| row | what it asks for | why this snapshot does not carry it |
|---|---|---|
| `a-surface-without-the-contour-is-refused` | the gpui surface feature | this build is headless, so `surface` is off and a machine with no display can build it |
| `every-pinned-page-in-the-repo-holds` | a rendered page with its pins | the snapshot ships no rendered page |
| `every-family-page-on-disk-holds` | a family page on disk | the same |
| `the-launcher-rule-answers-by-name` | a root `AGENTS.md` | the family fixture travels once, at `fixture/AGENTS.md`, and a second copy would drift |
| `a-tree-with-no-register-of-its-own-inherits-the-office-register` | the same fixture | the same reason |
| `an-ordinary-ticket-cannot-rewrite-the-declared-scope` | the `AGENTS.md` chain behind a ticket | the same path |
| `remove-tree-refused` | a directory under `probes/` | no such tree travels |
| `remove-scope-immutable` | the declaration at the trunk path | the answer is still a refusal by name, `remove-absent` |
| `ratchet-window` | `probes/ratchet/window.json` | a clone builds its window from its own ticket, `T-CLONE-0001` |
| `the-fixture-is-carried-from-the-office` | a fixture over 10,000 bytes at the root | the fixture is 55,274 bytes at `fixture/AGENTS.md` |

The clone at `3c523da` refuses the ten rows above and no others.

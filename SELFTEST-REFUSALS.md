# Selftest refusals in this snapshot

A clone of this branch carries its own register at `AGENTS.md`, copied once from the office fixture. A clone at `7fa91a1` holds every row whose files it carries. Four rows refuse here, and this file registers each one.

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
| `the-fixture-is-carried-from-the-office` | the tree held no register of its own | `AGENTS.md` travels at the root, and the carrier reads it there |
| `the-launcher-rule-answers-by-name` | the same | the same |
| `the-carried-fixture-is-the-real-one-by-size` | the same | the same |
| `a-tree-with-no-register-of-its-own-inherits-the-office-register` | the row named `civilians/` and the office parent | the row probes `src/` and accepts the root of the tree that runs it |
| `an-ordinary-ticket-cannot-rewrite-the-declared-scope` | the row wrote the office trunk path | the row writes the declaration this tree resolves |
| `remove-scope-immutable` | the row removed the office trunk path | the same |
| `remove-tree-refused` | the row removed a trunk directory | the row removes `src/`, which every tree has |

Every refusal that reaches a caller prints `REFUSED <code>: <detail>` in its own word, before any frame it carries.

## Registered refusals in this tree

| row | what it asks for | why this snapshot does not carry it |
|---|---|---|
| `a-surface-without-the-contour-is-refused` | the gpui surface feature | this build is headless, so `surface` is off and a machine with no display can build it |
| `every-pinned-page-in-the-repo-holds` | a rendered page with its pins | the snapshot ships no rendered page |
| `every-family-page-on-disk-holds` | a family page on disk | the same |
| `ratchet-window` | `probes/ratchet/window.json` for the office ticket | a clone builds its window from its own ticket `T-CLONE-0001`. An office window names roots the clone lacks |

## Registered refusals on a build runner

The runner is a clean Linux box with no office drive and no Debian store file. Seven rows refuse there and hold on the office machine. This register names them, so the CI gate stays strict about a new refusal.

| row | what it asks for | why the runner refuses it |
|---|---|---|
| `a-declared-root-without-its-project-in-the-ticket-is-refused` | a declared project root outside the tree | the runner has no `F:` or `D:` drive to reach one |
| `a-path-inside-an-argument-is-resolved` | a path into a sibling project | the same |
| `a-compiler-flag-outside-the-office-is-refused` | a compiler path outside the office | the same |
| `a-build-artifact-outside-the-office-is-refused` | a build output outside the office | the same |
| `a-screen-image-outside-the-project-is-refused` | a capture path outside the project | the same |
| `debian-store-app-refused` | the Debian store file | the runner has no such file |
| `debian-store-revision-refused` | a store revision | the same |

The clone refuses the four rows above and no others. All four carry a registration here.

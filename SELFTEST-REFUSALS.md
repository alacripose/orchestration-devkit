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

One reason covers all seven rows here. A row that names an office drive refuses on a runner with no such drive. A row that names the Debian store file refuses there too.

Both kinds of row hold on the office machine, so the runner is the cause.

The seven rows are:

- `a-declared-root-without-its-project-in-the-ticket-is-refused`
- `a-path-inside-an-argument-is-resolved`
- `a-compiler-flag-outside-the-office-is-refused`
- `a-build-artifact-outside-the-office-is-refused`
- `a-screen-image-outside-the-project-is-refused`
- `debian-store-app-refused`
- `debian-store-revision-refused`

That is a machine fact, not a tree fact, so it reads as one rule here.

The clone refuses the four rows above and no others. All four carry a registration here.

## Refusals in an office life

A life opened with `life --open` holds a sparse set of paths. That set is smaller than a clone, so ten rows refuse there. Each gets a verdict here: restore the path, repin the row, or register the reason.

| row | cause | verdict |
|---|---|---|
| `a-surface-without-the-contour-is-refused` | the life has no `surface` feature | registered, a life is headless |
| `the-contour-fixtures-exist` | `tests/fixtures` is outside the sparse set | restore, the fixtures belong in `LIFE_PATHS` |
| `every-family-page-on-disk-holds` | a life carries no page | registered, a life is not a page |
| `a-path-outside-the-office-is-work-outside-devkit` | the row names a declared project root | repin, the row reads the scope file this tree resolves |
| `a-ticketed-read-returns-the-digest-of-the-bytes` | the life root holds no register | restore, `AGENTS.md` belongs in `LIFE_PATHS` |
| `the-read-returns-the-bytes-rather-than-a-summary` | the same | restore, the same |
| `a-listing-carries-a-digest-over-the-listing` | the row lists `probes/` | restore, the row lists `src/` |
| `a-search-is-an-act-and-finds-what-is-there` | the row searches the register | restore, the same |
| `remove-tree-refused` | the row removes the office trunk path | repin, the row removes a path this tree resolves |
| `ratchet-window` | a life builds its window from its own ticket | registered, an office window names roots a life lacks |

Three verdicts cover them: restore, repin, register. Wren adds the restore paths to the door's sparse list. The two repins follow the resolver rule the clone rows already use.

## The carrier refusal

The commit route now names two identities, the writer and the carrier. The door refuses a carrier that has no row naming the writer, and the commit records nothing.

| refusal | when | verdict |
|---|---|---|
| `carrier-without-author-row` | the caller names a carrier and `--author-row` is absent, unreadable, or does not name the writer | registered, the commit refuses and records nothing |

The door's own selftest holds the refusal twice:

```
held      a-carrier-without-the-authors-row-is-refused answered "carrier-without-author-row"
held      a-carrier-whose-row-does-not-name-the-writer-is-refused answered "carrier-without-author-row"
```

The proof commit `0ac204b` carries Nell's own row text. Its two identity lines read:

```
Author: Nell <nell@family>
Commit: Orla <orla@family>
```

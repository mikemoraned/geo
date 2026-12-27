# Current Slice: make the reference docs stand alone

Milestone: V1 MVP

### Target

No reference doc refers to a research doc, by link or by name, as
[docs-style.md](../../../.claude/shared/memory/docs-style.md) requires. Each instead restates the
facts it takes from a research doc. On 2026-12-27, two reference docs link a research doc:

- **`docs/motis.md`** sends the reader to `docs/research/2026-12-08-great-britain-sources.md` for
  Great Britain's sources.
- **`crates/medallion/README.md`** links `docs/research/2026-10-03-sedona-nested-column-panic.md`
  twice, for the SedonaDB panic.

Both research docs stay, since the slices "Realtime data for the UK recorded as Ground Truth" and
"SedonaDB 0.6.0 and the arrow generation" build on them.

### Tasks

- [ ] Restate in `docs/motis.md` which converted timetables cover National Rail, and that no public
      realtime feed does. Drop the link.
- [ ] Restate in `crates/medallion/README.md` the panic's cause, and the SedonaDB change that fixes
      it. Drop both links.
- [ ] Search the reference docs for `research/` and for each research doc's name, and find none.
- [ ] Run `just test-doc-links`.

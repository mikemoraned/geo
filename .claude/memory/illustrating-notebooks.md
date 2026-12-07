# Notebooks that illustrate a post

A notebook built for a blog post shows what the work has already done. It creates nothing new.

- **It reads, and never runs.** It reads the runs, datasets, and results the store already holds,
  and never replays, re-scores, or derives them again. The post's numbers then equal those in the
  dated reports under `docs/evaluations/`, and the notebook costs no run's time.
- **A figure draws what the store holds.** Where a figure needs a curve, such as credit against
  lead, it plots the stored rows that trace it rather than computing the curve from settings.
- **Its text names what a figure draws, and nothing more.** Each text cell is a heading and a
  line saying what the figure or table below shows. The post carries the argument, so the notebook
  states no finding, such as which setting scores best.
- **A gap is a finding, not a cell.** If a figure needs data no run produced, raise it with the
  user. The answer is a run through the usual tools, recorded like any other, not a computation in
  the notebook.

Why: these notebooks illustrate what was done, so a figure that computes something afresh can
disagree with the record it illustrates. Their text is for the author alone, since no post shows
it, and a finding stated there goes stale when the example changes: "a narrower cone shows fewer
arrows" held for one session and failed on the next.

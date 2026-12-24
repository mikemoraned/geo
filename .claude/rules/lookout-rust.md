---
paths:
  - "apps/lookout/**/*.rs"
---

# Lookout Rust Rules

These rules add to [`rust.md`](shared/rust.md) for lookout's crates.

- **An age is an `Age`, never a bare number or duration.** A maximum age, a lookback, or any
  other measure of how old something may be is a positive span held in the `Age` newtype, whose
  constructor refuses zero and anything below it. Where no age applies, write `Option<Age>` and
  `None`, never an `Age` of zero. A signed duration such as `chrono::TimeDelta`, or an integer of
  minutes, lets a negative or zero age compile; the newtype makes one unrepresentable.
- **A span of time a person writes becomes a `Span`.** The text `humantime` reads becomes a `Span`,
  which refuses zero. An age read this way becomes an `Age` through `Span::age`.

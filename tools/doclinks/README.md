# doclinks

doclinks checks that the relative links between markdown files resolve. Every target file must
exist, and every `#heading` must name a heading the target has. This README covers what it checks
and how to run it.

## Running it

    cargo run --release -- <ROOT>...

doclinks checks every `.md` file under each root. It prints each broken link with the file it sits
in, and exits non-zero if any link is broken. It also exits non-zero if a root holds no markdown
file or cannot be read.

## What it checks

A walk under a root skips any directory whose name starts with `.`, and the generated trees
`target` and `node_modules`. A root itself is never skipped, so passing a dotted directory as a
root checks it.

[pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark) reads each file, so a link
inside a code span or a fenced block is not a link, and a `#` inside one is not a heading. A URL
is left alone. A `#heading` with no path is checked against the file it is written in.

A heading is compared in the form GitHub gives its anchor: lowercased, with spaces turned to
hyphens, and with punctuation other than `_` and `-` dropped. A link to a heading must use that
form.

## Testing

    cargo nextest run

# Current Slice: Blog posts describing `V1 alpha1` aiming towards Fosdem submission

### Target

We need to backfill blog posts on geo.houseofmoran.io which cover development so far up to `V1 alpha1` which is where we are now. This "devblog" will then be updated as we make further progress past `alpha1` on the way to `V1 MVP`.

We are also working towards a deadline (30th Nov) of submitting this as a 35 min or 10 min lightning talk for Fosdem 2027 on this for the "Geospatial devroom":
```
The Geospatial devroom will be back at FOSDEM 2027 for a full day of talks
and discussion.

We're looking for contributions from developers, researchers, practitioners,
hobbyists and anyone else working with free and open source geospatial
technology. If you're building something interesting, solving a difficult
problem, experimenting with new approaches or have lessons to share from a
real-world deployment, we'd like to hear from you.

Submit a talk proposal for the Geospatial devroom, taking place on Sunday,
31 January 2027 in Brussels, Belgium. Please also help spread the word by
sharing this Call for Participation within your geospatial and open source
communities.

## Suggested topics

The Geospatial devroom welcomes all things geo-related. Possible areas
include:

* Free and open source GIS software and tools
* Geodata visualisation and cartography
* Web mapping frameworks and libraries
* Spatial databases and data processing
* Mobile and field data collection
* OpenStreetMap and collaborative mapping
* Open geodata, standards and interoperability
* Machine learning and AI for geospatial applications
* Remote sensing and Earth observation
* Climate, environmental and sustainability applications
* Transport, mobility and urban planning
* Geospatial infrastructure, APIs and services
* Real-world deployments, case studies and lessons learned

This list isn't exhaustive.

## Important dates

- Monday, 30 November 2026: Submission deadline (midnight Brussels time)
- Monday, 7 December 2026: Notification of selected talks
- Sunday, 31 January 2027: Geospatial devroom at FOSDEM

## Submissions

To submit a proposal, visit https://fosdem.org/submit and select "Geospatial"
as the track.

We're planning 35-minute talks, including time for questions. We'll also have
some 10-minute lightning talk slots available. Please indicate your preferred
format when submitting.

## Code of conduct

Please review the FOSDEM code of conduct:

https://fosdem.org/2027/practical/conduct/

Cheers!
```

### Straw Man

All of the blog posts will be human-written with grammar/fact-checking support from Claude. Some have already been written:
* Main hub blog post: web/content/posts/2026-11-21.md, <https://geo.houseofmoran.io/posts/2026-11-21/>
* Running on real devices: web/content/posts/2026-11-22.md, <https://geo.houseofmoran.io/posts/2026-11-22/>

We additionally need at least another two:
* How Water Crossings were derived
* How Evaluation was done and why

For these we may need to put together / extend notebooks for the sake of capturing images for use in the blog. These can be captured simply e.g simple screenshot of bits of a notebook are sufficient. 

We may not need all of the above to be ready for the Fosdem submission, but we should at least have a <https://lookout.houseofmoran.io> site up with plausible.io support (so there is something stable to point at in the subsmission). This site should link to the <https://geo.houseofmoran.io/posts/2026-11-21/> page as the "About".

### Decisions

Decisions taken before starting, as each changes what gets built. Confirmed 2026-11-28, and the
page templates and the release version 2026-11-30.

- **The site moves to `lookout.houseofmoran.io`, origin included.** The domain is a certificate
  on the existing `lookout-hom` fly app, and `LOOKOUT_ORIGIN` names it. A passkey works only on
  the origin it was registered on, so each recording device registers again. Keeping the
  `lookout-hom.fly.dev` origin would spare that, but would leave recording on a different host
  from the one the proposal names.
- **Every page loads Plausible**: index, live, kiosk, signin, and record. All of them report to
  one Plausible site named for the new domain, as the blog reports to its own. The snippet is the
  site-specific one from Plausible's installation settings.
- **The index alone loads Plausible first, and templates then carry it to every page.** One page
  proves the snippet counts visits on the new domain, without pasting it into five hand-written
  files.
- **The pages become Askama templates, served through `askama_web` on the existing axum server.**
  A base template holds the shared head, the Plausible snippet, and the footer, and each page
  extends it. Askama compiles templates into the binary, so a broken one fails the build. cot.rs
  uses Askama too, so the templates carry over if the server later moves to it.
- **The server renders the footer's version from the build's git hash.** A page shows its version
  without a second request, and `version.js` goes.
- **Every page links to the 2026-11-21 post as its About.** The index carries the link in its
  text, and every page's footer carries it beside the version.
- **The site and the proposal come before the posts.** The submission deadline is midnight
  Brussels time on 30 November 2026. The proposal needs a stable link more than it needs the
  new posts.
- **The workspace carries one version, `1.0.0-alpha.1`, and every member inherits it.**
  `[workspace.package]` in `Cargo.toml` sets it, and each member's manifest says
  `version.workspace = true`. The version names the whole system, so no crate keeps a version of its
  own. SemVer spells V1 alpha1 as `1.0.0-alpha.1`.
- **Each page's footer shows the version and the git hash, as `1.0.0-alpha.1 (54a4cbaa)`.** The
  server reads the version from `CARGO_PKG_VERSION` at build time, beside `GIT_HASH`. `/version`
  keeps answering with the hash alone.
- **The version moves by hand, in one edit to `Cargo.toml`.** No crate is published, so a release
  tool would only rewrite one line.
- **The posts name the version as the site does, written by hand.** Each post states the version
  it was written at, so a later release leaves it unchanged.

#### Rejected / deferred

- **A separate host for recording.** Rejected with the fly.dev origin. It returns if registering
  the passkeys again turns out to cost more than a split host.
- **cot.rs.** Deferred. Adopting it rewrites the server and the passkey gate, and no cot.rs passkey
  support turned up. It returns as a slice of its own.
- **MiniJinja.** Rejected. It renders templates at runtime, so a mistake surfaces only when a page
  is served. It returns if editing a page without a rebuild comes to matter.
- **Showing the version as `V1 alpha1`.** Rejected. Reformatting SemVer for display takes code
  of its own, and the footer would then show a string found nowhere in the source.
- **A version on the device.** Deferred. `m5plus` is a workspace of its own, so it cannot inherit
  the version, and its panel shows none. It returns when the panel shows a version.
- **A release tool, such as `cargo-release`.** Rejected with publishing. It returns if a crate is
  published.

#### Open questions

- **What each post's pictures come from.** The water crossings notebooks are in
  `notebooks/water_crossings/`, and the evaluation ones in `notebooks/evaluation/`. The outline of
  each post decides which cells it captures, and whether a notebook needs extending first.

### Tasks

#### The FOSDEM proposal

- [x] Draft the Geospatial devroom proposal, its title, abstract, and preferred format, linking to the blog at <https://geo.houseofmoran.io/posts/2026-11-21/>
- [x] Submit the proposal at <https://fosdem.org/submit> before midnight Brussels time on
  30 November 2026 — yours to do

#### The posts

- [x] Finish the points of interest post, `web/content/posts/2026-11-28.md`, cutting the text it
  repeats from 2026-11-22, and clear its `draft` flag
- [ ] Outline the evaluation post, and choose which `notebooks/evaluation/` cells it captures
- [ ] Capture the evaluation pictures into `web/static/images/lookout/`
- [ ] Replace the `...` in the 2026-11-21 catch-up list with each post as it is published

#### lookout.houseofmoran.io

- [x] Point a `lookout.houseofmoran.io` CNAME at `lookout-hom.fly.dev`, and issue its
  certificate with `fly certs add`
- [x] Set `LOOKOUT_ORIGIN` in `fly.toml` to `https://lookout.houseofmoran.io`, and name the
  domain in the `deploy` recipe's comment — only after the certificate is issued
- [x] Create a `lookout.houseofmoran.io` site in Plausible
- [x] Load Plausible's site-specific snippet in `crates/server/static/index.html` alone, and
  remove the placeholder script from the other four pages
- [x] Link the 2026-11-21 post as About in the text of `crates/server/static/index.html`, and in
  every page's footer
- [x] State in `docs/web.md` that every page reports to Plausible and links to the About post
- [x] Deploy with `just deploy`, check that Plausible counts a visit to the index, and register
  each recording device's passkey on the new origin

#### Page templates

Only after the index's visit counts in Plausible.

- [x] Add `askama` and `askama_web`, with its axum feature, to `crates/server`
- [x] Move the five pages into `crates/server/templates/`, each extending a `base.html` that holds
  the shared head, the Plausible snippet, and the footer
  - The footer is `footer.html`, which each page includes, since the kiosk's sits inside its panel
- [x] Serve each page from an axum handler, keeping `/record` behind `require_signin` and each
  page's `Cache-Control`
- [x] Render the footer's version from the build's git hash in `base.html`, and delete
  `static/version.js`
  - Rendered in `footer.html`, and `/version` stays for anything that asks for the hash alone
- [x] Test over HTTP that every page carries the Plausible snippet, the About link, and the
  version
- [x] Describe the templates and the server-rendered version in `docs/web.md`

#### The release version

- [x] Set `version = "1.0.0-alpha.1"` under `[workspace.package]` in `Cargo.toml`, and replace
  `version = "0.1.0"` with `version.workspace = true` in each member's manifest
- [x] Render the footer in `crates/server/templates/footer.html` as
  `version: 1.0.0-alpha.1 (<git hash>)`, from `CARGO_PKG_VERSION` and `GIT_HASH`
- [x] Extend `crates/server/tests/server/pages.rs` to check every page shows `1.0.0-alpha.1`
  beside the hash
- [x] State in `docs/web.md` that the footer shows the workspace version, and in the server README
  where it comes from
- [ ] Deploy with `just deploy`, and check the footer on `https://lookout.houseofmoran.io`
- [x] Replace `V1 alpha1` with `1.0.0-alpha.1` in `web/content/posts/2026-11-21.md`,
  `2026-11-22.md`, and `2026-11-28.md`

#### Wrap-up

- [ ] Build the blog with `zola build` in `web/`, and follow each new post's links
- [x] Open each page of `https://lookout.houseofmoran.io`, and check that Plausible counts the visit

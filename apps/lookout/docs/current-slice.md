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

Decisions taken before starting, as each changes what gets built. Confirmed 2026-11-28.

- **The site moves to `lookout.houseofmoran.io`, origin included.** The domain is a certificate
  on the existing `lookout-hom` fly app, and `LOOKOUT_ORIGIN` names it. A passkey works only on
  the origin it was registered on, so each recording device registers again. Keeping the
  `lookout-hom.fly.dev` origin would spare that, but would leave recording on a different host
  from the one the proposal names.
- **Every page loads Plausible**: index, live, kiosk, signin, and record. All of them report to
  one Plausible site named for the new domain, as the blog reports to its own.
- **Every page links to the 2026-11-21 post as its About.** The index carries the link in its
  text, and every page's footer carries it beside the version.
- **The site and the proposal come before the posts.** The submission deadline is midnight
  Brussels time on 30 November 2026. The proposal needs a stable link more than it needs the
  new posts.

#### Rejected / deferred

- **A separate host for recording.** Rejected with the fly.dev origin. It returns if registering
  the passkeys again turns out to cost more than a split host.

#### Open questions

- **What each post's pictures come from.** The water crossings notebooks are in
  `notebooks/water_crossings/`, and the evaluation ones in `notebooks/evaluation/`. The outline of
  each post decides which cells it captures, and whether a notebook needs extending first.

### Tasks

#### lookout.houseofmoran.io

- [ ] Point a `lookout.houseofmoran.io` CNAME at `lookout-hom.fly.dev`, and issue its
  certificate with `fly certs add`
- [ ] Set `LOOKOUT_ORIGIN` in `fly.toml` to `https://lookout.houseofmoran.io`, and name the
  domain in the `deploy` recipe's comment — only after the certificate is issued
- [ ] Create a `lookout.houseofmoran.io` site in Plausible
- [ ] Load Plausible's script in each page under `crates/server/static/` and in
  `crates/server/gated/record/index.html`
- [ ] Link the 2026-11-21 post as About in the text of `crates/server/static/index.html`, and in
  every page's footer
- [ ] State in `docs/web.md` that every page reports to Plausible and links to the About post
- [ ] Deploy with `just deploy`, and register each recording device's passkey on the new origin

#### The FOSDEM proposal

- [ ] Draft the Geospatial devroom proposal, its title, abstract, and preferred format, linking
  `https://lookout.houseofmoran.io` — only after the site is up
- [ ] Submit the proposal at <https://fosdem.org/submit> before midnight Brussels time on
  30 November 2026 — yours to do

#### The posts

- [ ] Finish the points of interest post, `web/content/posts/2026-11-23.md`, cutting the text it
  repeats from 2026-11-22, and clear its `draft` flag
- [ ] Outline the water crossings post, and choose which `notebooks/water_crossings/` cells it
  captures
- [ ] Capture the water crossings pictures into `web/static/images/lookout/`
- [ ] Write the water crossings post in `web/content/posts/`
- [ ] Outline the evaluation post, and choose which `notebooks/evaluation/` cells it captures
- [ ] Capture the evaluation pictures into `web/static/images/lookout/`
- [ ] Write the evaluation post in `web/content/posts/`
- [ ] Replace the `...` in the 2026-11-21 catch-up list with each post as it is published

#### Wrap-up

- [ ] Build the blog with `zola build` in `web/`, and follow each new post's links
- [ ] Open each page of `https://lookout.houseofmoran.io`, and check that Plausible counts the visit

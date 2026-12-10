# Sources for Great Britain's trains after Aubin

*Assessment of 2026-12-08. It builds on
[2026-10-23-great-britain-capture.md](2026-10-23-great-britain-capture.md), whose server takes both
feeds from Aubin. The evidence is Transitous's repository, Aubin's public pages, certificate
transparency logs, each feed's documentation, and requests sent from the capture machine on
8 December. Whatever holds once the slice settles its sources belongs in [motis.md](motis.md).*

Which timetable and realtime feed a local Motis server for Great Britain can take, now that Aubin
no longer serves its feeds. It is for whoever chooses the server's sources. A timetable is a static
GTFS feed, and a realtime feed is GTFS-RT, as in the October assessment.

## Aubin withdrew its feeds on 18 November 2026

Transitous removed Aubin's two feeds on 18 November 2026, in PR #2703. The PR gives the reason:
"Aubin MaaS Limited can no longer afford to provide the data feeds to Transitous". Transitous's feed
proxy stopped requesting the feeds that evening. A Transitous maintainer then wrote: "Aubin can block
external requests now without affecting us."

On 8 December 2026, both feed URLs answer 403, with the body "Request forbidden by administrative
rules":

| Request | Response |
| --- | --- |
| `https://beta.aubin.app/gtfs/great_britain_gtfs.zip` | 403 |
| `https://realtime.aubin.app/great_britain_gtfsrt.binpb` | 403 |
| `https://beta.aubin.app/` | 200, Aubin's web app |

The timetable's 403 holds for the User-Agents of wget, curl, and lookout alike. The realtime feed's
403 holds over both IPv4 and IPv6. The same machine still gets Aubin's web app, so the refusal
targets the feeds rather than the machine.

## No public feed replaces `beta`

`beta.aubin.app` serves Aubin's web app, and the timetable sat under its `/gtfs/` path. The same path
on `aubin.app` answers 404.

Certificate transparency logs list 14 hostnames under `aubin.app`. Besides the company's site, the
web app, and the realtime feed, they name `api`, `auth`, `analytics`, `otp`, `portal`, `dev`,
`staging`, `otp.staging`, `realtime-test`, and `wcag22`. Aubin documents none of them as a public
feed. The development, staging, and test hosts are not offered to the public, and this assessment
sent them no request.

Aubin sells its data instead, through the Aubin Open Platform. Its page for organisations offers
"our GB-wide routing and live data", built on OpenTripPlanner. The live data includes "National
Rail live running information from Darwin", with "UK hosting with service level agreements". The
platform serves routing and live data to an organisation's own app. Access starts with an enquiry,
and the page names no price.

## What lookout's captures show

The local server's realtime held after Transitous stopped requesting Aubin's feeds, and failed a day
later:

- The Scotland trial, from 20:22 to 00:22 UTC on 18 November, held a realtime share of 0.975–0.994.
- The second side-by-side lost the local server's realtime from 19:04 UTC on 19 November. Its last
  seven polls held a share of 0.0.
- On 21 and 22 November, the server's fetches timed out while connecting. On that network, IPv6
  connections to Aubin timed out, while a request over IPv4 still got the feed.
- On 8 December, from another network, both IPv4 and IPv6 connect, and both get 403.

The cause of the loss at 19:04 stays unconfirmed, since the server's log from that hour is lost.
Aubin refusing the server's requests fits, and so does a network whose IPv6 connections time out.
That Motis tries IPv6 without falling back to IPv4 is inferred from those timeouts, not read in
Motis's source.

Transitous's half of the side-by-side ran on gb-transit's timetable, not Aubin's. Its trip ids name
the dataset `gb-national-rail`, the source Transitous added on 18 November. That timetable has no
realtime feed, so Transitous marked no leg realtime. The side-by-side therefore compares two
producers' timetables, each with shapes Motis computed. Its legs join because both producers build a
trip id from the train's schedule UID, as `{UID}_{start}_{end}`.

## Two timetables cover National Rail

Two producers publish a National Rail timetable each night, with no key:

| | gb-transit | TravelWhiz |
| --- | --- | --- |
| URL | `https://github.com/planarnetwork/gb-transit/releases/latest/download/gtfs-national-rail-only.zip` | `https://storage.travelwhiz.app/generated-gtfs/gb-nationalrail.gtfs.zip` |
| Source | Rail Delivery Group's CIF timetable | Darwin's data |
| Size on 8 December | 24.6 MB | 152 MB |
| Key for realtime | `trip_id`: the UID, and the schedule's first and last dates | `realtime_trip_id`: the UID and the run date |
| Realtime feed | None | None |
| Licence | Rail Delivery Group's RSP data licence, OGL v3.0 for the DfT's NaPTAN, and the National Rail Enquiries Knowledgebase licence | CC BY 4.0 for its own additions, with each source under its own licence |
| Transitous | Its National Rail source since 18 November 2026 | Unused |

### gb-transit

[gb-transit](https://github.com/planarnetwork/gb-transit), from Planar Network, builds three feeds
each night from the CIF timetable. Transitous imports the National Rail only feed. That feed leaves
out metro, bus, and ship services, Eurostar, the Underground, and the Tyne and Wear Metro. A build
that fails MobilityData's GTFS validator is not released. Releases stay for thirty days, except the
first release of each month, which stays longer.

The release of 8 December covers 8 December 2026 to 8 March 2027, and holds 278,847 trips. Its
documentation states six decisions that matter to the server:

- **Trip ids.** `trip_id` is the UID with the schedule's first and last dates, such as
  `C00049_20260517_20261206`. It leaves out the short-term plan indicator, so an amended schedule
  keeps its trip's id. A second schedule with the same id takes a `_2` suffix.
- **Stop ids.** A stop is its NaPTAN ATCO code: `910GCLPHMJC` for Clapham Junction station, and
  `9100CLPHMJC15` for its platform 15. A call naming no platform takes `9100CLPHMJC`.
- **Route ids.** A route is the operator's ATOC code, or a brand where an operator runs more than
  one, such as `LN` and `WM` for West Midlands Trains. `gb-rail.lua` sets route types for `LN` and
  `WM` already, as Transitous's script does.
- **Replacement buses.** Rail replacement buses carry route type 714. `gb-rail.lua` drops them with
  every other route that is not rail.
- **Service days.** A service day runs to 02:00, so a train leaving at 00:35 runs at `24:35:00` on
  the day before.
- **Bank holidays.** The timetable leaves out bank holiday running. A train that skips bank holidays
  runs on them in the feed.

`trip_short_name` holds the retail service id, which never parses as a train number. Motis computes
the shapes afresh under `route_shapes` mode `all`, whatever shapes the feed carries.

### TravelWhiz

TravelWhiz's timetable still updates each night: the file was last modified at 20:12 UTC on
7 December 2026. Its `realtime_trip_id` remains the key a bridge from Darwin needs. TravelWhiz
publishes no realtime feed, as in October.

### Aubin's last build

The local server holds Aubin's build of 16 November, downloaded on 18 November. Its calendar runs
to May 2027, but the server receives no amendments and no realtime for it.

## No public realtime feed covers National Rail

No public GTFS-RT feed for National Rail was found on 8 December 2026:

- Transitous has carried no realtime for National Rail since 18 November.
- Searches of GitHub and the web found no running feed converted from Darwin.
- TransitRadar consumes Darwin's Push Port and Network Rail's TRUST feed, and republishes neither as
  GTFS-RT. It sends anyone wanting a train's own data to the feeds.
- National Rail Enquiries' open data portal is being retired, and its products are moving to the Rail
  Data Marketplace. TransitRadar reports this, with no date.

### NationalRailGB-GTFS-RT plans one

NationalRailGB-GTFS-RT, from TracksideTransport, plans a feed converted from Darwin. Its repository
dates from 20 November 2026 and holds documentation alone. Its tracking issue states that
"Implementation has not started". Its last commit is from 20 November, and its newest issue from
1 December. The design:

- It consumes Darwin Real Time Train Information v2.0 over Kafka, through the Rail Data Marketplace.
- It publishes TripUpdates, Alerts, and VehiclePositions inferred from Darwin's actual times.
- It publishes a timetable of its own, built from Darwin's timetable files, for its realtime to bind
  to.
- It computes shapes from OpenStreetMap with pfaedle.
- It runs on a Raspberry Pi.

Its code is under AGPL-3.0. Its reading of the Darwin agreement permits a free feed: distribution is
allowed "but not for commercial gain", and published data credits National Rail. A local server
using the feed would import that project's timetable with it.

## A bridge from Darwin

A bridge of lookout's own can turn Darwin's messages into GTFS-RT. It needs:

- An account at the Rail Data Marketplace, with a subscription to Darwin Real Time Train
  Information. Both are free. The marketplace approves each account by hand, within hours to days,
  and each subscription renews yearly.
- One running consumer per set of credentials. A Kafka consumer group shares its messages out among
  its consumers, so a second consumer takes part of the feed from the first.
- New code: a Kafka consumer, a parser for Darwin's messages, and a GTFS-RT server keyed by the
  trip each message names.

The trackside project, AGPL-3.0 and begun in October 2026, consumes Darwin through the Rail Data
Marketplace. It serves its own API rather than GTFS-RT, and documents the accounts, products, and
Kafka topics.

Darwin forecasts and records times at stops, so even with a bridge a train's position stays
interpolated along its leg.

## Options for the slice's realtime

1. **Ask Aubin for access.** Aubin withdrew the free feeds over their cost, and sells live data
   through its Open Platform. Its address for enquiries is `hello@aubin.app`.
2. **Build lookout's own bridge from Darwin**, as [A bridge from Darwin](#a-bridge-from-darwin)
   sets out. TravelWhiz's `realtime_trip_id` maps a Darwin train to a trip directly. Against
   gb-transit's timetable, the bridge finds the trip from the UID and the run date. That trip's id
   starts with the UID, and its calendar runs on that date.
3. **Wait for NationalRailGB-GTFS-RT**, or contribute to it. The server would then take both its
   timetable and its realtime feed.
4. **Capture without realtime**, from gb-transit's timetable. The capture keeps the shapes and the
   scheduled times, and loses the realtime arrivals the slice's target names.

## Open questions

- Whether Aubin grants lookout access, and on what terms.
- Whether NationalRailGB-GTFS-RT ships a feed, and when.
- What share of Darwin's trains a bridge resolves against gb-transit's trip ids.

## References

- [Transitous PR #2703](https://github.com/public-transport/transitous/pull/2703) — Aubin's
  withdrawal, and the move to gb-transit and the Bus Open Data Service
- [Transitous `feeds/gb.json` at `f0dbad3a`](https://github.com/public-transport/transitous/blob/f0dbad3a0e5876645fd9302ee7c6452e6a037a84/feeds/gb.json)
  — the National Rail source since 18 November
- [Aubin for organisations](https://aubin.app/b2b/) — the Open Platform
- [Aubin launches its Mobility as a Service Open Platform](https://aubin.app/2025/05/12/powering-the-future-of-british-journeys-aubin-launches-its-mobility-as-a-service-open-platform/)
  — the platform's scope
- [crt.sh, certificates for `aubin.app`](https://crt.sh/?q=%25.aubin.app) — Aubin's hostnames
- [gb-transit README at `677aa573`](https://github.com/planarnetwork/gb-transit/blob/677aa57331c4c7871d05b10c2f7b359125bdd2fa/README.md)
  — the three feeds, and how each night's build is validated
- [gb-transit, Using this data](https://planarnetwork.github.io/gb-transit/feeds/using-this-data/)
  — identifiers, service days, and what the feed leaves out
- [gb-transit release `feed-2026-12-08`](https://github.com/planarnetwork/gb-transit/releases/tag/feed-2026-12-08)
  — `feed-meta.json`, with the window and the trip counts
- [TravelWhiz GB-Bus-Train-Metro-GTFS](https://github.com/travelwhiz-ltd/GB-Bus-Train-Metro-GTFS/blob/466bd95d45ad4695d7c0adf5fdad457f9badc0d0/README.md)
  — `realtime_trip_id`
- [NationalRailGB-GTFS-RT README](https://github.com/TracksideTransport/NationalRailGB-GTFS-RT/blob/987a9476c5f7bbc5c0a43a85241245a148271415/README.md),
  [its licences](https://github.com/TracksideTransport/NationalRailGB-GTFS-RT/blob/987a9476c5f7bbc5c0a43a85241245a148271415/docs/licences.md),
  and [its tracking issue](https://github.com/TracksideTransport/NationalRailGB-GTFS-RT/issues/1)
  — the design, the Darwin agreement, and the project's status
- [trackside, Getting the data](https://github.com/carbonarok/trackside/blob/64d8979f9ea186559429f3a094ef22ae68adfcfc/docs/data-feeds.md)
  — Rail Data Marketplace accounts, products, and Kafka topics
- [TransitRadar, where the data comes from](https://transitradar.co.uk/data) — Darwin, TRUST, and
  the move to the Rail Data Marketplace

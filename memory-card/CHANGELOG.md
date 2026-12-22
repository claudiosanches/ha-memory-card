# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.1] - 2026-12-22

### Changed

- A barcode scan shows how many UPCitemdb lookups are left today. Once they
  run out, it says when lookups resume instead of saying the database did not
  answer, and Memory Card stops asking UPCitemdb until then.

### Security

- Dependencies are up to date. This includes a serde_json release that fixes
  three security advisories in how it reads JSON (RUSTSEC-2026-0649,
  RUSTSEC-2026-0650 and RUSTSEC-2026-0659).

## [0.2.0] - 2026-11-27

### Added

- Optional username on store accounts (such as a PSN Online ID, Xbox
  gamertag, Nintendo Account or Steam profile name), shown on the account
  card and when picking an account for a copy.

### Changed

- The Memory Card integration is in the Marketplace's catalog, so the docs
  install it by searching for it there.
- Slug fields are hidden in forms by default (slugs are still made from the
  name); turn on the `show_slugs` app option to show and edit them.

### Fixed

- Hardware in Spanish and Brazilian Portuguese calls a loose console one
  without its box, with its own wording apart from a loose game.

## [0.1.1] - 2026-11-27

First release.

### Added

- One collection for the household: games, their platform and region
  releases, and every copy, physical or digital.
- Copy details: device, store, condition, edition, purchase date, price,
  estimated value, barcode, notes and up to 20 photos.
- Bundles, for one copy holding several games, such as a collection on a
  single cartridge.
- Wishlist, with **Got it** to move a copy into the collection.
- Library as a cover grid, a compact list or a table of copies, with a search
  that ignores case and accents, and filters kept in the address.
- Labels to group and filter games.
- Hardware: consoles, handhelds and PCs that copies live on, and
  controllers, accessories and toys, with condition, price, value, photos,
  the wishlist, stats and a CSV file of their own.
- Store accounts that own digital copies apart from the device they are on,
  each with its store, its person and the platforms it holds.
- Manage pages for accounts, stores, platforms, play statuses and labels,
  with every IGDB platform ready to switch on.
- Maintenance: missing details filled in one game at a time, and duplicates.
- IGDB covers, summaries, genres, game modes, player counts, other names and
  time to beat, with regional covers for Japan, Korea and Europe.
- Hours to beat as a library filter and in **Pick for me**.
- Sync with IGDB, and reviews of close matches and of titles that differ on
  IGDB.
- Uploaded covers, which IGDB never replaces.
- Use without IGDB, and without the internet when `external_services` is off.
- Personal play: each person keeps their own play status, sessions and
  backlog, and only they change it.
- **Played today**, a play history with the copy and minutes, and **Pick for
  me** from your backlog.
- Play statuses you add, each counting as backlog, playing, on hold, finished
  or not counted.
- Stats for the collection and your own play.
- Household page comparing everyone's play this month, this year or all time.
- A history of each person's play statuses, so a finished game still counts
  after its status changes again.
- Sidebar app, signed in as your Home Assistant user.
- Managers who change the collection while everyone else browses it, and
  `viewers_track_progress` for viewers to keep their own play.
- Sensors for the household and for each person, through the Memory Card
  integration or MQTT discovery.
- Picks rolled from a button, an action or MQTT.
- NFC tags that log play when scanned, and `tag_readers` for readers with no
  user, such as ESPHome ones.
- Barcode scans that check whether you own a box, then add it with its name
  from UPCitemdb.
- Home Assistant backups of the collection, covers and photos, and a copy of
  the database before each upgrade that changes its structure.
- CSV import and export, with a preview, a blank template, common headers
  and statuses from other spreadsheets and collection apps, and updates by
  `copy_id`.
- English, Spanish and Brazilian Portuguese, in the app and its docs.
- 12 themes, each in light and dark.
- `date_format` and `currency` options.

[Unreleased]: https://github.com/claudiosanches/ha-memory-card/compare/v0.2.1...dev
[0.2.1]: https://github.com/claudiosanches/ha-memory-card/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/claudiosanches/ha-memory-card/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/claudiosanches/ha-memory-card/releases/tag/v0.1.1

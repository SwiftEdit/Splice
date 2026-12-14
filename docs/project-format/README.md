# Splice project formats

A Splice project is a folder (since format 2). Its format version is the
`version` field at the top of `project.ron`.

| Format | What changed |
|---|---|
| [1](v1.md) | One `.splice` JSON file, times in timeline frames |
| [2](v2.md) | Splice Project Format v2: a project folder (`project.ron`, `library.db`, `Timelines/`, `Media/`, `Backups/`, `Cache/`), times in ticks |

## Opening and upgrading

Splice opens every format from `OLDEST_VERSION` (1) on and saves the newest.
A format 1 file is upgraded into a project folder next to it, named after
the file (" 2", … if that exists); the old file is left as it was. Files of
a newer format are refused ("made with a newer version of Splice").

When the format changes:

1. Keep a reader for the old format in `crates/splice-core/src/format/`
   (`v1.rs` reads format 1) and convert to the new one on open.
2. Bump `FORMAT_VERSION` and describe the new format here as `v<n>.md`.

Conversions only ever add or rename; nothing a user made is dropped.

## Exported projects

"File > Export Project…" packs a project into one `.spliceproj2` file (a
zip): `project.ron`, `library.db`, `Timelines/` and the media inside the project folder,
plus, by default, media linked from elsewhere (under `Media/`, with the
packed library pointing there). `Backups/` and `Cache/` are left out. It is only for moving or archiving a
project; opening one unpacks it into a new project folder next to it.

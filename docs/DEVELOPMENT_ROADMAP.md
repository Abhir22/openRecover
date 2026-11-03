# Development Roadmap

1. Add fixture generators and end-to-end synthetic disk-image tests with original
   hashes and measured complete/partial rates.
2. Parse JPEG entropy safely, all PNG chunk rules, and nested BMFF `moov`/`mdat`,
   fragmented `moof`, HEIF meta/item location/reference boxes.
3. Add decoder-backed FFmpeg validation and duration extraction.
4. Implement case SQLite storage, UTC timestamps, structured logs, resumable scans,
   and a report generated from stored results.
5. Implement authorized ADB logical media acquisition, then controlled AndroidQF
   and PhotoRec subprocess adapters with version/log capture.
6. Add E01 through a proven library/tool boundary and read-only removable-media
   imaging.
7. Only then build the Angular/Electron forensic UI.


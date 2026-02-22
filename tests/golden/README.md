# Golden Image Baselines

This folder stores small, deterministic PNG baselines for visual regression checks.

Guidelines:
- Use small dimensions (for example `320x180`) to keep CI fast.
- Prefer short synthetic clips from `tests/support/fixtures.rs`.
- Regenerate baselines only when visual behavior intentionally changes.

Suggested command pattern:

```bash
cargo run -- <audio-file> --quiet -w 320 -H 180 --save tests/golden/<name>.png
```

When adding a new golden file, include a matching test that compares dimensions and a simple pixel checksum before adding stricter image diffs.

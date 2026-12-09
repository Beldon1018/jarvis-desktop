# Qiyu Release

This release contains the Windows and macOS desktop builds produced by GitHub Actions.

## Assets

- `Qiyu.dmg` — macOS Universal build for Intel and Apple Silicon
- `Qiyu-Setup-*-x64.exe` — Windows installer
- `Qiyu-*-windows-x64.zip` — Windows portable build
- `SHA256SUMS*.txt` — release checksums

## Build and trust notes

- The macOS app currently uses ad-hoc signing. It is not yet signed with an Apple Developer ID or notarized.
- The Windows binaries are currently unsigned and may show a SmartScreen warning.
- See `QIYU-V2-REBUILD-PLAN.md` for the independent Qiyu Deck v2 rebuild plan.

## Source and license

This project is released under the MIT License. Third-party notices and historical attribution remain in the repository.

# Security policy

## Reporting a vulnerability

Please report security problems privately. Do not open a public issue.

Use GitHub private vulnerability reporting: open <https://github.com/codewithbalaji/musicfast/security/advisories/new> (the "Report a vulnerability" button on the repository's Security tab). Include the version (`musicfast --version`; on Windows `.\musicfast.exe --version | Out-String`), your distribution or Windows version, and the steps to reproduce. Do not attach private music or personal data: reports are not the place for it.

This is a personal project. I aim to answer within 7 days and to fix confirmed problems in the next release, with credit to you if you want it. Please allow time for a fix before you publish details.

## Supported versions

There is no release yet. Once v0.1.0 is published, only the latest 0.1.x release receives security fixes.

| Version | Supported |
|---------|-----------|
| latest release | yes |
| anything older | no |

## Verifying a download

Release files come with `SHA256SUMS` and a build-provenance attestation: `sha256sum -c SHA256SUMS` on Linux, `Get-FileHash -Algorithm SHA256 <file>` on Windows, or `gh attestation verify <file> --repo codewithbalaji/musicfast`. The Windows exe is not code-signed, so SmartScreen may warn; only download it from the project's GitHub Releases.

## What counts

In scope:

- Parsing untrusted audio files, tags and cover art (lofty, symphonia).
- The JSON state files, the data folder, its lock file and the one-time folder move from `rust-music-player` to `musicfast`.
- Folder scanning (symlinks are not followed).
- A release asset that does not match its checksum or provenance.

Out of scope: SmartScreen warnings for the unsigned exe, and bugs in the operating system's audio stack, the GPU driver or the compositor (report those upstream).

## Privacy model in short

There is no network code and no telemetry: `deny.toml` bans HTTP and TLS crates on the shipped targets. Nothing is uploaded and nothing phones home. Music files are only read. The app writes only its own JSON state and a lock file in its data folder (see the README, "Data and config").

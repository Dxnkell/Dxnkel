# Release packaging, licence compliance and verification

_Last reviewed: 2026-12-15._

The portable Windows release is built and packaged by `scripts/build-release.ps1`
and published by `.github/workflows/release.yml` on a `vX.Y.Z` tag. This document
records what ships, how the licence obligations are met, and how a download is
verified. It does **not** cover cutting a release — that needs an explicit tag
and authorisation.

## What the package contains

`dxnkel-win64.zip` (and the same payload in `dxnkel-linux-x86_64.tar.gz`):

| File | Purpose |
|---|---|
| `dxnkel.exe` | the runtime |
| `dxnkel-launcher.exe` | the launcher |
| `LICENSE` | the GNU GPL v3 text |
| `NOTICE` | copyright, VODKA + upstream attribution, the record of DXNKEL changes |
| `README.md`, `CHANGELOG.md` | documentation |
| `shader-replace/*.dxil` (+ `nvidia-od/` where present) | replacement shaders |
| `linux/{setup,run,common}.sh`, `linux/README.md` | Linux helpers |
| `scripts/get-runtimes.ps1` | optional runtime downloader |
| `licenses/*.txt` | third-party notices (D3D12MA, VI-Ultrawide) |

`DXNKEL-Setup.exe` (NSIS) installs the same files and its uninstaller is derived
from this exact list. `SHA256SUMS.txt` carries a digest for every published
asset.

## Licence compliance (GPL-3.0-or-later)

DXNKEL is a fork of [VODKA](https://github.com/skuza-oss/vodka) and the whole
work is **GPL-3.0-or-later**. To convey it, GPLv3 (Sec. 4–5) requires the licence
text and the attribution notices to travel with the binary:

- `LICENSE` (the GPL text) and `NOTICE` (copyright + upstream attribution + the
  dated list of DXNKEL changes) both ship in every package. The packaging test
  (`scripts/tests/build-release.ps1`) asserts both are present in the ZIP and the
  Linux archive, so a build that drops either fails CI.
- Third-party component notices ship under `licenses/`.
- Internal crate names (`larp-*`), `LARP_*` variables and data folders are left
  unchanged; only user-facing identity is DXNKEL. This keeps upstream history and
  attribution intact.

The corresponding source for a conveyed binary is this repository at the tagged
commit, which satisfies GPLv3's source-availability requirement.

## Download verification

1. The workflow attaches `SHA256SUMS.txt` to the release.
2. A user verifies a download with `Get-FileHash dxnkel-win64.zip -Algorithm SHA256`
   (PowerShell) or `sha256sum -c SHA256SUMS.txt` (Linux) before running it.

## Code signing (optional; not configured)

The release is **unsigned** today. Signing needs a code-signing certificate,
which is a secret and must never be committed or placed in an environment
variable in this repository. To add signing later, the certificate owner would:

1. Store the certificate as an encrypted GitHub Actions secret (e.g.
   `WINDOWS_PFX_BASE64` + `WINDOWS_PFX_PASSWORD`), never in the tree.
2. Add a signing step to `release.yml` after the build, using `signtool` on
   `dxnkel.exe`, `dxnkel-launcher.exe` and `DXNKEL-Setup.exe`, before the hashes
   are computed so `SHA256SUMS.txt` covers the signed binaries.

Until a certificate is available this stays a documented option, not an
implemented step, so the pipeline never implies a signature it does not have.

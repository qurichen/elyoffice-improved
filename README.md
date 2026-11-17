# Ely Office Improved

An offline-first desktop office suite based on [ElyOffice](https://git.zacharyzhang.com/ZacharyZhang-NY/ElyOffice) at commit `0d991e1c715859abd1282981fd46989e7e2319c7`. This fork focuses on Windows document fidelity, file safety, and recovery. Original authorship and licences are retained.

## Supported scope

The Windows alpha candidate covers **ElyDoc** (DOCX, ODT), **ElyTable** (XLSX, ODS, CSV import), and **ElyShow** (PPTX, ODP). The R38 portable bundle is a candidate for validation. Use copies of important files while validation is in progress.

See the [platform status](docs/validation/STATUS.md), [alpha acceptance criteria](docs/validation/WINDOWS-ALPHA.md), and [validation history](docs/validation/INDEX.md).

The 2026-11-17 source preview includes [local file mark inspection](docs/file-marks.md): selective TXT/DOCX/ODT character and metadata cleanup to a new copy, selective PDF Info/XMP cleanup, and read-only image/specific-scheme checks with an explicitly configured local runtime. See [this source update and remaining limits](PUBLICATION.md). Existing portable shortcuts and installers are not updated by a source push.

## Build on Windows

1. Set up the pinned Rust MSVC toolchain, Visual Studio C++ Build Tools, Windows SDK, and Cygwin as described in the [Windows build guide](docs/windows-build.md).
2. Run `scripts/fetch-references.sh` and `scripts/build-libreoffice.sh` from Cygwin to build the patched LibreOfficeKit engine.
3. In the x64 developer shell, select the SDK resource compiler as shown in the guide, then build the three apps and their worker.

```powershell
cargo build --locked -p ely-doc -p ely-table -p ely-show -p ely-lok --bins
```

Use the [alpha acceptance criteria](docs/validation/WINDOWS-ALPHA.md) for the scoped lint command and portable bundle validation. For macOS and Linux recipes, see the [historical build notes](docs/validation/INDEX.md#other-platforms).

[AGPL-3.0-or-later](LICENSE) · [Third-party licences and sources](docs/licenses.md)

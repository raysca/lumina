# Security Policy

## Reporting a Vulnerability

If you discover a security or data-safety vulnerability in Lumina — including issues in catalog/XMP file handling, URL video import (`lumina-core/src/net_import`), or self-update manifest verification (`lumina-core/src/update`) — please **do not open a public GitHub issue**.

Instead, report it privately using [GitHub Security Advisories](https://github.com/raysca/lumina/security/advisories/new).

Please include:
- A clear description of the vulnerability and potential impact
- Steps to reproduce or a minimal proof of concept
- The Lumina version or commit hash and operating system affected

## Scope Notes

- Lumina is a local-first desktop application with no background network services or accounts.
- Network activity occurs only on user-initiated update checks and user-initiated URL video imports; see [docs/updates.md](docs/updates.md) and [docs/network-import.md](docs/network-import.md).
- For non-security bugs, please use the [Bug Report template](https://github.com/raysca/lumina/issues/new?template=bug_report.yml).

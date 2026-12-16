**English** · [简体中文](SECURITY.zh-CN.md)

# Security and integrity reports

Please send security concerns through the repository's [private vulnerability reporting form](https://github.com/gswxy/genesis/security/advisories/new). If unavailable, open an issue requesting a private contact channel without disclosing technical details. Do not post credentials, infrastructure details, private logs or personal data. Include the affected release, observable impact and a minimal offline reproduction using a local instance.

Only the current 1.x line is maintained. The published experiment is separately pinned. Test on disposable, independent data under an unprivileged account. Use public endpoints within the [read policy](docs/API.md). The read interface confers no permission to test the live infrastructure or modify it. Verify downloads against independently retained checksums before extracting files or loading snapshots. Do not execute unreviewed binaries.

For a non-sensitive scientific discrepancy, report the earliest failing step, command, toolchain, checksums, prior link and expected versus observed value in an issue. Retain the original evidence. A fault that could change the trajectory requires stopping affected progress, preserving the last consistent state and reviewing a fix on a copy. A new rule set requires explicit approval and a public record.

# Security policy

## Supported versions

Fixes go into the [latest release](https://github.com/erikpuw/puwbar/releases/latest). Older versions are not patched, so please check that the problem still happens there.

## Reporting a vulnerability

Please do not open a public issue, discussion or pull request.

[Report it privately on GitHub](https://github.com/erikpuw/puwbar/security/advisories/new), or open the repository's Security tab and choose "Report a vulnerability". Only you and the maintainer can see the report.

Please include:

- the PuwBar version and your Windows version
- the steps to reproduce the problem
- what an attacker could do with it

Remove passwords, tokens and personal data from logs and screenshots before you attach them.

## Areas of interest

- The library that PuwBar loads into Windows Explorer: where it is stored, and whether another program could replace it
- The files and shared memory that the app and that library use to talk to each other
- The installer, the uninstaller and the Start with Windows task, which can run as administrator

PuwBar is published only at [github.com/erikpuw/puwbar](https://github.com/erikpuw/puwbar). Problems in copies from other sites cannot be fixed here.

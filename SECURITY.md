# Security policy

ingame-overlay is part of the Mumcord project. The [Mumcord security policy](https://github.com/Mumcord/mumcord/blob/main/SECURITY.md) applies to it in full: what to expect after a report, disclosure, and the rules for testing.

## Supported versions

Security fixes are made for the **latest release** and ship as a new patch release. Older releases do not get fixes; please update to the latest release.

## Reporting a vulnerability

**Do not report vulnerabilities in public issues, pull requests or discussions.**

Report privately through GitHub:

**<https://github.com/Mumcord/ingame-overlay/security/advisories/new>**

Only you and the maintainers can read the report. If you cannot use this form, open a normal issue that only says you would like to report a security problem and asks for a private channel. Do not include any details in it.

A good report contains the ingame-overlay version, your distribution and graphics driver, the game, what an attacker can achieve and what they need for it (for example: a local process of another user, or a crafted message), and steps to reproduce.

## What counts as a vulnerability

- A crash, hang, out-of-bounds access or unbounded memory use in a game or in the application, reachable through the IPC channel, for example with a malformed message.
- A process of another user that can connect to the endpoint, feed content to games or read it.
- The layer making a game crash or misbehave where it should draw nothing.

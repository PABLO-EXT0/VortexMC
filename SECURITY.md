# Security policy

## Reporting a vulnerability

Please report privately, not in a public issue: use **Security > Report a vulnerability** on the project's GitHub page (private vulnerability reporting). Include the VortexMC version, your system, what an attacker gains, and steps or a proof of concept. Diagnostics from Settings > Security & privacy are redacted and useful to attach; check them first.

You can expect a first reply within 7 days and a fix or a plan within 30 days for serious problems. Credit is given in the changelog if you want it.

## Supported versions

Only the latest release gets security fixes. The launcher updates itself; updates are signed.

## In scope

Anything that lets outside data (a modpack, instance zip, mod jar, server, API answer or update) write outside its folder, run code without the review the launcher promises, leak tokens or personal data, or get past update verification.

## Out of scope

Mods themselves: a mod you choose to install runs with your privileges, like any Java program. Problems that need an attacker who already controls your user account. Problems in Minecraft or in third-party mods, which belong with their authors.

How the launcher protects you is described in [docs/SECURITY.md](docs/SECURITY.md).

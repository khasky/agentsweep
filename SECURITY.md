# Security policy

## Reporting a vulnerability

Report privately through GitHub, not in a public issue:

[Open a private security advisory](https://github.com/khasky/agentsweep/security/advisories/new)

Do not open a public issue, pull request, or discussion for a security problem, and do not post it anywhere else until a fix has shipped.

Useful in a report:

- what an attacker can do, and what they need first (local access, a crafted folder layout, a malicious symlink or junction);
- where it lives — a file, or a rule (which group deleted or reached what);
- the OS and version, the agentsweep version, and how it was installed (release archive, `cargo install`, built from source);
- the smallest reproduction you have — the folder layout, a script that builds it, or numbered steps.

Never include real credentials, session transcripts, or another person's data. A redacted excerpt is enough.

## What to expect

- Acknowledgement within 7 working days.
- A first assessment (accepted / not a vulnerability / needs more detail) within 14 working days.
- Fixes ship in a normal release; a critical one gets an out-of-band release.
- Public disclosure is coordinated with you once the fix ships, or 90 days after the report — whichever comes first.
- Credit in the release notes and the advisory if you want it — say so in the report.

This is a solo, unpaid project: there is no bug bounty.

## Scope

In scope: this repository — what agentsweep reads and deletes on your machine, including any way to make it delete outside the home folder, follow a link or junction, or remove something a rule did not list.

Out of scope: vulnerabilities in Claude Code, Codex, or any other agent whose files agentsweep reads — report those to their own programs. Also out of scope: findings that require an attacker who already has code execution as your OS user, or social engineering of the maintainer.

## Safe harbor

Research done in good faith under this policy is welcome. Stay within your own accounts and machines, do not degrade anything for anyone else, and give a reasonable window before disclosing. Under those conditions there will be no legal action from this project.

## Supported versions

Only the latest published release receives security fixes. It is listed on the [releases page](https://github.com/khasky/agentsweep/releases).

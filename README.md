<div align="center">

# agentsweep

A terminal tool that finds and deletes what AI coding agents leave behind on disk.

[![License](https://img.shields.io/github/license/khasky/agentsweep)](LICENSE) [![Version](https://img.shields.io/github/package-json/v/khasky/agentsweep?color=blue)](./package.json) [![GitHub issues](https://img.shields.io/github/issues/khasky/agentsweep)](https://github.com/khasky/agentsweep/issues) [![CI](https://github.com/khasky/agentsweep/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/khasky/agentsweep/actions/workflows/build.yml) ![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-blue.svg) [![Sponsor](https://img.shields.io/badge/sponsor-%E2%9D%A4-ea4aaa.svg?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/khasky)

[What it cleans](#what-it-cleans) · [Install](#installation) · [Usage](#usage) · [Safety](#safety) · [Development](#development) · [Contributing](#contributing) · [Reporting a vulnerability](#reporting-a-vulnerability) · [Support](#support) · [License](#license)

<sub>Built with <b>Rust</b> · <b>Ratatui</b></sub>

</div>

## What it cleans

Agents such as Claude Code and Codex keep every session, every generated image and every past release of themselves in the home folder, and skill installers create an empty config folder for every agent they know. agentsweep scans for these and shows each group with its size before anything is removed.

Groups marked **safe** hold leftovers nobody reads and start ticked:

- empty agent folders in the home folder (`.roo`, `.kiro`, `.trae` and about fifty more);
- an empty bare Git repository created in the home folder by a stray `git init --bare`;
- `.claude.json` backups and temporary copies;
- old Codex releases in `~/.codex/packages/standalone/releases`, keeping the one `current` points to;
- Codex temporary files in `~/.codex/.tmp`.

Groups marked **review** hold history or output someone may still want, so they start unticked:

- Claude Code session transcripts in `~/.claude/projects` (the `memory` folder of each project is never touched);
- Claude Code file-edit history in `~/.claude/file-history`;
- `~/.claude-mem` when the claude-mem plugin is no longer installed;
- Codex sessions in `~/.codex/sessions`;
- Codex generated images in `~/.codex/generated_images`;
- Codex config backups (`config.toml.bak*`, `hooks.json.bak*`);
- rows of the Codex thread history database (`thread_history_*.sqlite`) that belong to sessions whose files are gone. The rows are dropped and the database is compacted.

Every age-based group keeps what changed within the last N days, one by default.

## Installation

Download the archive for your platform from the [releases page](https://github.com/khasky/agentsweep/releases), unpack it, and run `agentsweep`. Or build it from source:

```bash
cargo install --git https://github.com/khasky/agentsweep --locked
```

## Usage

```bash
agentsweep
```

The scan runs on start and lists every group it found, largest first.

| Key | Action |
| --- | --- |
| `↑` `↓` or `j` `k` | Move between groups |
| `Space` | Tick or untick a group |
| `a` | Tick or untick everything |
| `Enter` | Show every path in the group |
| `+` `-` | Keep one day more or less, and rescan |
| `r` | Rescan |
| `c` | Delete the ticked groups, after a `y` to confirm |
| `q` or `Esc` | Quit |

## Safety

- Deletion is permanent: nothing goes to the Recycle Bin or the Trash.
- A path outside the home folder is refused, even if a rule produced it.
- Links and junctions are removed as links; their targets are never entered or deleted.
- Close Codex and Claude Code before deleting their data, so no session is being written while its files go.

## Development

Prerequisites: Rust (stable) and, for the commit hook and release tooling, Node.js 18+ with pnpm.

```bash
pnpm install         # installs the commit-msg hook
cargo run            # or: pnpm dev
cargo test --all-targets
```

The gates CI runs, and the commit convention, are in [CONTRIBUTING.md](./CONTRIBUTING.md). Cutting a release is in [docs/releasing.md](docs/releasing.md).

## Contributing

Contributions are welcome! Fork the repo, create a branch, and open a pull request — see [CONTRIBUTING.md](./CONTRIBUTING.md) for the workflow.

Commits follow [Conventional Commits](https://www.conventionalcommits.org/) (e.g. `feat: …`, `fix: …`); a `commit-msg` hook enforces the format.

## Reporting a vulnerability

**Please do not open a public issue for security problems.** Report privately through GitHub's [Security Advisories](https://github.com/khasky/agentsweep/security/advisories/new) — see [SECURITY.md](./SECURITY.md).

## Support

If **agentsweep** is useful to you, you can support development:

- [GitHub Sponsors](https://github.com/sponsors/khasky)
- [Patreon](https://www.patreon.com/khasky)
- [Ko-fi](https://ko-fi.com/khasky)

## License

This project is licensed under the MIT License. See the [LICENSE](./LICENSE) file for details.

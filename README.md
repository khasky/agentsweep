<div align="center">

<img src="icons/128x128.png" width="104" alt="agentsweep">

# agentsweep

A desktop tool that finds and deletes what AI coding agents leave behind on disk.

[![License](https://img.shields.io/github/license/khasky/agentsweep)](LICENSE) [![Version](https://img.shields.io/github/package-json/v/khasky/agentsweep?color=blue)](./package.json) [![GitHub issues](https://img.shields.io/github/issues/khasky/agentsweep)](https://github.com/khasky/agentsweep/issues) [![Downloads](https://img.shields.io/github/downloads/khasky/agentsweep/total)](https://github.com/khasky/agentsweep/releases) [![CI](https://github.com/khasky/agentsweep/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/khasky/agentsweep/actions/workflows/build.yml) ![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-blue.svg) [![Sponsor](https://img.shields.io/badge/sponsor-%E2%9D%A4-ea4aaa.svg?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/khasky) [![Emojery](https://api.emojery.app/badge/github/khasky/agentsweep.svg)](https://emojery.app/react?t=github/khasky/agentsweep)

[What it cleans](#what-it-cleans) · [Install](#installation) · [Usage](#usage) · [Safety](#safety) · [Development](#development) · [Contributing](#contributing) · [Reporting a vulnerability](#reporting-a-vulnerability) · [Support](#support) · [License](#license)

<sub>Built with <b>Rust</b> · <b>GPUI</b> (<b>GPUI Kit</b>)</sub>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/dark.png">
  <img src="docs/screenshots/light.png" width="760" alt="agentsweep window listing groups of agent leftovers with their sizes">
</picture>

</div>

## What it cleans

Agents such as Claude Code and Codex keep every session, every generated image and every past release of themselves in the home folder, and skill installers create an empty config folder for every agent they know. agentsweep scans for these and shows each group with its size before anything is removed.

Groups marked **safe** hold leftovers nobody reads and start ticked:

- empty agent folders in the home folder (`.roo`, `.kiro`, `.trae` and about fifty more), including those that hold only a `.gitignore`;
- an empty bare Git repository created in the home folder by a stray `git init --bare`;
- `.claude.json` backups and temporary copies;
- old Codex releases in `~/.codex/packages/standalone/releases`, keeping the one `current` points to;
- Codex temporary files in `~/.codex/.tmp`, with the marketplace backups inside it;
- Codex sandbox logs (`sandbox.*.log`);
- Claude Code shell snapshots, session environment and debug state in `~/.claude`;
- Claude Code binaries a Windows update left in `~/.local/bin` (`claude.exe.old.*`);
- Claude Code MCP server logs in the `claude-cli-nodejs` cache folder;
- Claude Code plugin versions marked with `.orphaned_at`;
- Copilot CLI logs in `~/.copilot/logs` and opencode logs in `~/.local/share/opencode/log`;
- `~/.mcp-auth/mcp-remote-<release>` folders (`mcp-remote-v1`, which holds the tokens in use, stays).

Groups marked **review** hold history or output someone may still want, so they start unticked:

- Claude Code session transcripts in `~/.claude/projects` (the `memory` folder of each project is never touched);
- Claude Code file-edit history in `~/.claude/file-history`;
- `~/.claude-mem` when the claude-mem plugin is no longer installed;
- Claude Code temporary files (scratchpads, task output) in the Windows temp folder;
- Claude Code settings backups (`settings.json.bak*`);
- the Python environment in `~/.claude/security/agent-sdk-venv`;
- the Claude desktop app's virtual machine (`vm_bundles`), whose disk also holds the Cowork home folder;
- Codex sessions in `~/.codex/sessions` and `~/.codex/archived_sessions`;
- Codex generated images in `~/.codex/generated_images`;
- Codex config backups (`config.toml.bak*`, `hooks.json.bak*`);
- Codex files in the Windows temp folder (`codex_image.*`, `codex-config.toml.bak`);
- rows of the Codex thread history database (`thread_history_*.sqlite`) that belong to sessions whose files are gone. The rows are dropped and the database is compacted;
- Copilot CLI downloaded packages and opencode cached service binaries;
- opencode and Kilo checkpoint snapshots in `~/.local/share/<agent>/snapshot`;
- Antigravity browser recordings in `~/.gemini/antigravity*/browser_recordings`;
- browser profiles kept by the Chrome DevTools and Playwright MCP servers, which hold the sites the agent signed in to;
- Playwright run artifacts, throwaway browser profiles and its transform cache in the Windows temp folder.

Every age-based group keeps what changed within the last N days, one by default.

## Installation

Download the archive for your platform from the [releases page](https://github.com/khasky/agentsweep/releases), unpack it, and run `agentsweep`. Or build it from source:

```bash
cargo install --git https://github.com/khasky/agentsweep --locked
```

## Usage

Run `agentsweep`: a window opens, the scan starts, and every group it found is listed, largest first.

- **Tick a group** by clicking its row. **Safe only**, **All** and **None** tick in bulk.
- **See the paths** in a group with the arrow at the end of its row.
- **Keep the last N days** with `−` and `+`; each change rescans.
- **Clean selected** deletes the ticked groups after a confirmation.
- **Light, dark or system theme** is chosen with the three icons in the header and remembered between runs.
- **The GitHub icon** in the header opens this repository in the browser.

## Safety

- Deletion is permanent: nothing goes to the Recycle Bin or the Trash.
- A path outside the home folder is refused, even if a rule produced it.
- Links and junctions are removed as links; their targets are never entered or deleted.
- Close Codex and Claude Code before deleting their data, so no session is being written while its files go.

## Development

Prerequisites: Rust (stable) and, for the commit hook and release tooling, Node.js 18+ with pnpm. On Linux the build also needs the libraries GPUI links against:

```bash
sudo apt-get install -y libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev libx11-xcb-dev libfontconfig-dev
```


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

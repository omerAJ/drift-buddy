# Drift Buddy 🫧

A little face in the corner that tells you when Claude forgets the plan.

## Install

Paste this into Claude Code:

> install this https://github.com/omerAJ/drift-buddy

## Use

Just chat. Your buddy drafts the goal from your first message. Tap **Looks right** or edit it.

😊 on goal · 👀 exploring · 😬 drifting · 😵 lost · 😴 asleep

Drifting? Type a steer in the buddy. It reaches Claude right away, even if Claude is idle.

Drag the buddy anywhere. Pull an edge to resize: it hugs its content and steps between a dock, a list and the full view. Click a face to open that session.

In any session:

- `/drift-buddy:pause` · `/drift-buddy:resume`: everything off or on
- `/drift-buddy:detach` · `/drift-buddy:attach`: just this session
- `/drift-buddy:model sonnet`: pick the model for checks (default `haiku`)

## Remove

> uninstall drift buddy

## Install (for Claude Code)

1. Pick the file for this computer, download it into a new temp folder, and unpack it there with `tar -xzf <file>`:
   - macOS Apple Silicon: `drift-buddy-macos-arm64.tar.gz`
   - macOS Intel: `drift-buddy-macos-x64.tar.gz`
   - Windows x64: `drift-buddy-windows-x64.tar.gz`
   - Linux x64: `drift-buddy-linux-x64.tar.gz`

   URL: `https://github.com/omerAJ/drift-buddy/releases/latest/download/<file>`.
   No match? Clone the repo, run `cargo build --release -p drift`, and use `target/release/drift` (status line and hooks, no window).
2. In that folder run `./drift setup` (Windows: `.\drift.exe setup`). It installs the plugin, adds the status line (backing up `settings.json` first), self-tests, and opens the buddy. Show the user its output.
3. Tell the user: "Done. Start a new Claude Code session and say hi to your buddy."

Updating is the same three steps.

To uninstall, run `drift uninstall` from `~/.claude/plugins/data/drift-buddy-drift-buddy/bin/`. It removes the plugin, the status line and all buddy data.

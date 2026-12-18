# Drift Buddy 🫧

A little face in the corner that tells you when Claude forgets the plan.

## Install

Paste this into Claude Code:

> install this https://github.com/omerAJ/drift-buddy

Or run one line in a terminal:

- macOS / Linux: `curl -fsSL https://raw.githubusercontent.com/omerAJ/drift-buddy/main/install.sh | sh`
- Windows (PowerShell): `irm https://raw.githubusercontent.com/omerAJ/drift-buddy/main/install.ps1 | iex`

Nothing to build: it downloads a ready-made 4 MB release and sets everything up. Then start a new Claude Code session.

## Use

Just chat. Your buddy drafts the goal from your first message. Tap **Looks right** or edit it. Add rules Claude must keep (say, "Use Bun, not npm") with **+ Add a rule**, and tap any rule to change it.

One buddy per open chat. It leaves when you close the terminal, `/clear`, or switch chats, and comes back with its goal when you resume that chat.

😊 on goal · 👀 exploring · 😬 drifting · 😵 lost · 😴 asleep

Drifting? Type a steer in the buddy. It reaches Claude right away, even if Claude is idle.

Drag the buddy anywhere. Pull an edge to resize: it hugs its content and steps between a dock, a list and the full view. Click a face to open that session. Tap the ☾ moon to let it nap (no recaps, no checks, no cost); tap again to wake it. In the small dock, hover over the faces and the moon slides out.

In any session:

- `/drift-buddy:open`: bring the window back after you closed it
- `/drift-buddy:pause` · `/drift-buddy:resume`: nap or wake, everywhere (same as the moon)
- `/drift-buddy:detach` · `/drift-buddy:attach`: just this session
- `/drift-buddy:model sonnet`: pick the model for checks (default `haiku`)

## Remove

> uninstall drift buddy

## Install (for Claude Code)

1. Run the line for this computer and show the user its output:
   - macOS, Linux, or Git Bash on Windows: `curl -fsSL https://raw.githubusercontent.com/omerAJ/drift-buddy/main/install.sh | sh`
   - Windows PowerShell: `irm https://raw.githubusercontent.com/omerAJ/drift-buddy/main/install.ps1 | iex`

   It downloads the prebuilt release, then runs `drift setup`, which installs the plugin, adds the status line (backing up `settings.json` first), self-tests, and opens the buddy.
2. Tell the user: "Done. Start a new Claude Code session and say hi to your buddy."

If that line can't run: download `https://github.com/omerAJ/drift-buddy/releases/latest/download/drift-buddy-<name>.tar.gz` (`<name>` is `macos-arm64`, `macos-x64`, `windows-x64` or `linux-x64`) into a new temp folder, unpack it there with `tar -xzf`, and run `./drift setup` (Windows: `.\drift.exe setup`). No release for this computer? Clone the repo, run `cargo build --release -p drift`, and use `target/release/drift` (status line and hooks, no window).

Updating is the same.

To uninstall, run `drift uninstall` from `~/.claude/plugins/data/drift-buddy-drift-buddy/bin/`. It removes the plugin, the status line and all buddy data.

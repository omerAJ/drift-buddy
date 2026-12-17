# Drift Buddy: design notes

A tiny companion that shows, at a glance, whether each Claude Code session still remembers what we're trying to do. It **shows** drift. It never fixes it. The human steers.

Mockups: `mockups-1.png` (expanded, portrait and landscape), `mockups-2.png` (sizes, all-sessions grid, steer flow), `mockups-3-statusline.png`. Source of each mockup (HTML, for exact colours and spacing): `source/*.dc.html`. Match the spirit, not every pixel.

---

## How it should feel

- **Calm.** It lives in the corner of your eye. You shouldn't have to read it to know how things are: the colour and the face tell you.
- **Honest.** It says how sure it is, shows what it saw, and admits when it can't see a session.
- **Friendly, never naggy.** A small blob with a face. It doesn't pop up, talk, beep or scold, and it's always one click to hide or snooze.
- **Simple.** If a feature needs explaining, cut it.

## Principles from research

1. **Live in the periphery, come forward only when needed** (calm technology: Weiser & Brown; Amber Case). By default, the buddy is small and quiet. It moves up a size only when you hover or after two drift checks in a row.
2. **Glanceable means one idea per size** (Apple widgets and Live Activities guidance). We have three sizes: **Minimal** (face), **Compact** (face + mood + `doing → why`) and **Expanded** (everything). The face stays in the same spot at every size.
3. **False alarms kill trust** (alarm-fatigue research). Drifting needs two checks in a row. Exploring never alerts. Every verdict has a **Not drift** button, and dismissals are logged.
4. **Don't be Clippy.** Nothing interrupts, no unprompted pop-ups, easy to turn off, no lecturing.
5. **Never colour alone** (WCAG 1.4.1). Each mood has its own colour, face, word and status-line glyph, and the colours also differ in lightness.
6. **Calibrate trust, don't maximise it** (human-AI interaction guidance). Show the evidence ("Seen: edited Toolbar.tsx ×4"), say how sure the check is ("fairly sure"), and use no fake-precise drift percentages.
7. **Motion is loud in the periphery.** No idle animation by default. On a mood change, play one soft transition (the face eases into its new expression, about 400 ms). Respect `prefers-reduced-motion`.

## The model

| Field | Who writes it | Notes |
|---|---|---|
| **Goal** | Drafted from your first message by a small model; you confirm or edit | One line, the outcome |
| **Done when** | Same | How we'll know |
| **Rules** | Your exact words, picked up from your messages | Guardrails that hold even during exploration |
| **Claude's take** | Claude, in two lines from memory, every few turns and after each compaction | **What** it's doing + **why** that serves the goal |
| **Seen** | Hooks (files touched, commands run, whether the last recap named the goal) | The evidence |

**Goal lifecycle:** draft → *Looks right* (or it locks itself at the first compaction, or after about 10 turns) → locked. Only the human changes a locked goal. A clear pivot in the human's messages shows a small "New goal?" card, and the goal changes only if they tap it. Editing offers **Save & tell Claude** (sent as a steer) or **Wording only** (silent).

**Drift isn't "doing something else".** Drift is doing something Claude can't tie back to the goal.

## Moods

| Mood | Meaning | Colour | Face | Status glyph | Tether |
|---|---|---|---|---|---|
| On goal | Working straight toward "Done when" | mint `#7CE0B5` | smile | `✓` | straight line |
| Exploring | Side quest with a clear *why*; a tag counts its turns | blue `#8AB4FF` | eyes up, little "o" | `↗` | curved but taut |
| Drifting | *Why* missing or vague, or the side quest ran long without returning | amber `#FFB547` | wobbly mouth | `~` | slack, dashed |
| Lost the plot | *Why* contradicts the goal, or a rule is broken | coral `#FF7A7A` | frown, worried brows | `✗` | snapped |
| Asleep | Session idle or closed | grey `#8A889C` | closed eyes | `z` | none |
| Can't see | Hooks silent or state stale | grey, dashed outline | `?` face | `?` | none |

Only **Drifting** and **Lost** get a coloured window edge and open the steer box by default. Every other mood stays quiet.

## The tether (signature element)

Between the **Goal** card and the **Claude is…** card is a short line with the *why* beside it. Its shape *is* the verdict: straight, curved, slack and dashed, or snapped. You can read the state without reading any words.

## Sizes and layouts

- **Minimal:** a vertical dock of 40 px faces, one per session. A coloured ring marks a session that needs you.
- **Compact:** a pill about 60 px tall: face, mood word, `doing → why`, session name.
- **Expanded:** portrait (about 360 px wide) and landscape (about 880 px wide), chosen by the window's aspect ratio. Resize freely: the layout steps between sizes at breakpoints.
- **Many sessions:** **stack** (one buddy; swipe, arrow keys or the dots to switch) or **grid** (all sessions, the ones that need you first). Any card can pop out into its own always-on-top window.

## Steering

1. Type a note and press **Send steer**. It's sent with the goal and what drifted.
2. A tracker shows **Sent → Delivered → Rechecked**, with real timestamps.
3. After the recheck, the face relaxes. No confetti.

If Claude is idle, the steer waits for your next message (or goes straight in if a channel is enabled). Say this plainly in the UI.

## Status line

`<glyph> <mood> · <doing> → <why> · <one extra fact>`, coloured by mood. Examples are in `mockups-3-statusline.png`.

## Tokens

- Background `#15151C`, deep background `#0E0E13`, surface `#1F1F29`, raised `#282834`, line `#34343F`
- Text `#F3F1EA`, secondary `#B3B1C2`, tertiary `#8A889C` (all pass 4.5:1 on the backgrounds)
- Type: **Bricolage Grotesque** 700 (mood word, titles), **Inter** (body), **JetBrains Mono** (labels, session names, status line)
- Radii: window 26, cards 16–20, chips and pills fully round. Spacing on a 4 px grid, mostly 6 / 10 / 12 / 16.

## Voice

Short, plain and kind, about Claude, never about the user. "Busy with something it can't tie to the goal." Not "WARNING: agent off-task".

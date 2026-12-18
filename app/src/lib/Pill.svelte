<script lang="ts">
  import { doingWhy, idle, MOOD, type Session } from "./api";
  import Face from "./Face.svelte";

  let { s, name, now, paused = false, onpick }: { s: Session; name: string; now: number; paused?: boolean; onpick: () => void } = $props();

  let m = $derived(paused ? MOOD.asleep : MOOD[s.shown]);
  let dw = $derived(doingWhy(s));
  let line = $derived.by(() => {
    if (paused) return "paused";
    if (s.shown === "asleep") return `Idle ${idle(s.last_event_at, now)}`;
    if (!s.goal) return "drafting the goal…";
    if (s.shown === "lost" && s.rules.some((r) => r.status === "broken")) {
      const r = s.rules.find((r) => r.status === "broken")!;
      return `${dw.doing} · breaks “${r.text}”`;
    }
    return dw.doing ? (dw.why ? `${dw.doing} → ${dw.why}` : dw.doing) : (s.goal.text);
  });
</script>

<button class="pill" data-drag class:alert={s.needs_you && !paused} style="--c:{m.color}" onclick={onpick} title="Open {name}">
  <Face mood={s.shown} size={36} {paused} />
  <span class="words">
    <span class="word" style="color:{m.color}">{paused ? "Napping" : m.word}</span>
    <span class="line">{line}</span>
  </span>
  <span class="name">{name}</span>
</button>

<style>
  .pill {
    display: flex; align-items: center; gap: 12px; width: 100%; height: 60px; padding: 0 14px 0 10px;
    border-radius: 999px; background: var(--surface); border: 1.5px solid var(--surface); color: var(--text); text-align: left;
    transition: border-color 300ms, background 160ms, scale 160ms cubic-bezier(0.3, 1.5, 0.5, 1);
  }
  .pill:hover { background: var(--raised); }
  .pill:active { scale: 0.98; }
  @container (max-width: 300px) { .name { display: none; } .pill { gap: 10px; padding-right: 12px; } }
  .pill.alert { border-color: var(--c); }
  .words { display: flex; flex-direction: column; gap: 2px; flex-grow: 1; min-width: 0; }
  .word { font-size: 14px; font-weight: 600; }
  .line { font-size: 12px; color: var(--text-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .name { font: 11px "JetBrains Mono", monospace; color: var(--text-3); flex-shrink: 0; max-width: 110px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>

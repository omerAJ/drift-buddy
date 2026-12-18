<script lang="ts">
  import { doingWhy, idle, MOOD, type Session } from "./api";
  import Face from "./Face.svelte";

  let { s, name, now, paused = false, onpick }: { s: Session; name: string; now: number; paused?: boolean; onpick: () => void } = $props();

  let m = $derived(paused ? MOOD.asleep : MOOD[s.shown]);
  let dw = $derived(doingWhy(s));
  let broken = $derived(s.rules.find((r) => r.status === "broken"));
  let doing = $derived(s.shown === "asleep" ? `Idle ${idle(s.last_event_at, now)}` : s.recap?.doing || dw.doing || s.goal?.text || "Listening for the goal");
  let why = $derived(
    s.shown === "asleep" ? (dw.doing ? `last: ${dw.doing}` : "") : broken ? `breaks “${broken.text}”` : dw.why,
  );
</script>

<button class="card" data-drag class:alert={s.needs_you && !paused} style="--c:{m.color}" onclick={onpick}>
  <span class="top">
    <Face mood={s.shown} size={40} {paused} />
    <span class="who">
      <span class="name">{name}</span>
      <span class="word" style="color:{m.color}">{paused ? "Napping" : m.word}</span>
    </span>
  </span>
  <span class="doing">{doing}</span>
  {#if why}<span class="why">→ {why}</span>{/if}
</button>

<style>
  .card {
    display: flex; flex-direction: column; align-items: stretch; gap: 8px; padding: 14px; text-align: left;
    border-radius: 18px; background: var(--surface); border: 1.5px solid var(--surface); color: var(--text); min-height: 120px;
    transition: border-color 300ms, background 160ms, scale 160ms cubic-bezier(0.3, 1.5, 0.5, 1);
  }
  .card:hover { background: var(--raised); }
  .card:active { scale: 0.985; }
  .card.alert { border-color: var(--c); }
  .top { display: flex; align-items: center; gap: 10px; }
  .who { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .name { font: 11px "JetBrains Mono", monospace; color: var(--text-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .word { font: 700 17px/1.1 "Bricolage Grotesque", sans-serif; }
  .doing { font-size: 13px; line-height: 1.4; }
  .why { font-size: 12px; color: var(--text-2); }
</style>

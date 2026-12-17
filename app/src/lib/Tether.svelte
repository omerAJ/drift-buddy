<script lang="ts">
  import { MOOD, type Mood } from "./api";

  let { mood, why }: { mood: Mood; why: string } = $props();

  // The line's shape is the verdict: straight, curved, slack, snapped, or gone.
  const PATHS: Record<Mood, { d: string; dash: string }> = {
    on_goal: { d: "M14 2 L14 54", dash: "none" },
    exploring: { d: "M14 2 C 26 18, 2 38, 14 54", dash: "none" },
    drifting: { d: "M14 2 C 2 10, 26 18, 14 28 C 2 38, 26 46, 14 54", dash: "4 6" },
    lost: { d: "M14 2 L14 18 L19 23 M9 33 L14 38 L14 54", dash: "none" },
    asleep: { d: "", dash: "none" },
    unknown: { d: "", dash: "none" },
  };
  let p = $derived(PATHS[mood]);
  let color = $derived(MOOD[mood].color);
</script>

<div class="tether">
  <svg width="28" height="56" viewBox="0 0 28 56" aria-hidden="true">
    {#if p.d}
      <path d={p.d} fill="none" stroke={color} stroke-width="3" stroke-linecap="round" stroke-dasharray={p.dash} />
    {/if}
  </svg>
  {#if why}
    <div class="why"><span style="color:{color}">Why:</span> {why}</div>
  {/if}
</div>

<style>
  .tether { display: flex; align-items: center; gap: 10px; padding: 0 14px; height: 56px; }
  svg { flex-shrink: 0; }
  .why { font-size: 13px; line-height: 1.35; }
  .why span { font-weight: 600; }
</style>

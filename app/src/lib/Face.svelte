<script lang="ts">
  import { MOOD, type Mood } from "./api";

  let { mood = "on_goal", size = 64, paused = false, ring = false }: { mood?: Mood; size?: number; paused?: boolean; ring?: boolean } = $props();

  const FACES: Record<Mood, { mouth: string; eyes: "normal" | "look" | "sleep"; brows?: boolean }> = {
    on_goal: { mouth: "M22 39 Q32 48 42 39", eyes: "normal" },
    exploring: { mouth: "M30 42 a3 3 0 1 0 6 0 a3 3 0 1 0 -6 0", eyes: "look" },
    drifting: { mouth: "M22 41 Q27 36 32 41 Q37 46 42 41", eyes: "normal" },
    lost: { mouth: "M23 45 Q32 36 41 45", eyes: "normal", brows: true },
    asleep: { mouth: "M27 42 L37 42", eyes: "sleep" },
    unknown: { mouth: "M27 40 Q27 35 32 35 Q37 35 37 39 Q37 42 32 43 L32 46", eyes: "normal" },
  };

  let shownMood = $derived<Mood>(paused ? "asleep" : mood);
  let f = $derived(FACES[shownMood]);
  let color = $derived(MOOD[shownMood].color);
  let title = $derived(paused ? "Paused" : MOOD[mood].word);
</script>

<div class="face" class:ring class:dashed={shownMood === "unknown"} style="--c:{color}; width:{size}px; height:{size}px">
  {#key shownMood}
    <svg width={size} height={size} viewBox="0 0 64 64" role="img" aria-label={title} class="pop">
      <title>{title}</title>
      <rect x="4" y="6" width="56" height="52" rx="24" fill={color} class="body"
        stroke={shownMood === "unknown" ? "#B3B1C2" : "none"} stroke-dasharray="4 3" stroke-width={shownMood === "unknown" ? 2 : 0} />
      {#if f.eyes === "normal"}
        <ellipse cx="24" cy="28" rx="4" ry="5" fill="#15151C" />
        <ellipse cx="40" cy="28" rx="4" ry="5" fill="#15151C" />
      {:else if f.eyes === "look"}
        <ellipse cx="27" cy="25" rx="4" ry="5" fill="#15151C" />
        <ellipse cx="43" cy="25" rx="4" ry="5" fill="#15151C" />
      {:else}
        <path d="M19 29 Q24 33 29 29 M35 29 Q40 33 45 29" fill="none" stroke="#15151C" stroke-width="3" stroke-linecap="round" />
      {/if}
      {#if f.brows}
        <path d="M17 23 L27 19 M47 23 L37 19" fill="none" stroke="#15151C" stroke-width="3" stroke-linecap="round" />
      {/if}
      <path d={f.mouth} fill="none" stroke="#15151C" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  {/key}
</div>

<style>
  /* --tilt comes from the window while you carry it: the face leans into the motion. */
  .face { position: relative; flex-shrink: 0; border-radius: 40%; rotate: var(--tilt, 0deg); transform-origin: 50% 85%; }
  .face.ring { box-shadow: 0 0 0 3px #15151C, 0 0 0 5px var(--c); }
  svg { display: block; }
  .body { transition: fill 400ms ease; }
  /* One soft transition on a mood change; nothing idles. */
  .pop { animation: settle 400ms ease-out; transform-origin: 50% 60%; }
  @keyframes settle {
    0% { transform: scale(0.9, 1.06); }
    60% { transform: scale(1.03, 0.98); }
    100% { transform: scale(1, 1); }
  }
  @media (prefers-reduced-motion: reduce) {
    .pop { animation: none; }
    .body { transition: none; }
  }
</style>

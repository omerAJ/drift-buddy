<script lang="ts">
  import { untrack } from "svelte";
  import { MOOD, type Mood } from "./api";

  let { mood = "on_goal", size = 64, paused = false, ring = false, lag = 0 }: { mood?: Mood; size?: number; paused?: boolean; ring?: boolean; lag?: number } = $props();

  const FACES: Record<Mood, { mouth: string; eyes: "normal" | "look" | "sleep"; brows?: boolean }> = {
    on_goal: { mouth: "M22 39 Q32 48 42 39", eyes: "normal" },
    exploring: { mouth: "M30 42 a3 3 0 1 0 6 0 a3 3 0 1 0 -6 0", eyes: "look" },
    drifting: { mouth: "M22 41 Q27 36 32 41 Q37 46 42 41", eyes: "normal" },
    lost: { mouth: "M23 45 Q32 36 41 45", eyes: "normal", brows: true },
    asleep: { mouth: "M27 42 L37 42", eyes: "sleep" },
    unknown: { mouth: "M27 40 Q27 35 32 35 Q37 35 37 39 Q37 42 32 43 L32 46", eyes: "normal" },
  };

  // `lag` lets a row of faces doze off (or wake) one after another.
  let dozing = $state(untrack(() => paused));
  $effect(() => {
    const p = paused;
    if (!lag) {
      dozing = p;
      return;
    }
    const t = setTimeout(() => (dozing = p), lag);
    return () => clearTimeout(t);
  });
  // Nodding off lets out a couple of z's. Only on the change itself, never on its own.
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let zs = $state(0);
  let wasDozing = untrack(() => dozing);
  $effect(() => {
    const d = dozing;
    if (d && !wasDozing && !calm) untrack(() => zs++);
    wasDozing = d;
  });
  let shownMood = $derived<Mood>(dozing ? "asleep" : mood);
  let f = $derived(FACES[shownMood]);
  let color = $derived(MOOD[shownMood].color);
  let title = $derived(paused ? "Napping" : MOOD[mood].word);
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
  {#key zs}
    {#if zs}<span class="zz" aria-hidden="true" style="--fs:{Math.max(9, size * 0.24)}px; --up:{-size * 0.5}px"><i>z</i><i>z</i></span>{/if}
  {/key}
</div>

<style>
  /* --tilt comes from the window while you carry it: the face leans into the motion. */
  .face { position: relative; flex-shrink: 0; border-radius: 40%; rotate: var(--tilt, 0deg); transform-origin: 50% 85%; }
  .face.ring { box-shadow: 0 0 0 3px #15151C, 0 0 0 5px var(--c); }
  svg { display: block; }
  .zz { position: absolute; right: 2%; top: 12%; width: 0; height: 0; pointer-events: none; }
  .zz i {
    position: absolute; left: 0; bottom: 0; font: italic 700 var(--fs) "Bricolage Grotesque", sans-serif; color: #f3d27a;
    opacity: 0; animation: zz 1300ms cubic-bezier(0.3, 0.6, 0.4, 1) 120ms forwards;
  }
  .zz i:nth-child(2) { font-size: calc(var(--fs) * 1.3); animation-delay: 420ms; }
  @keyframes zz {
    0% { opacity: 0; transform: translate(0, 0) rotate(-10deg); }
    25% { opacity: 1; }
    100% { opacity: 0; transform: translate(calc(var(--fs) * 0.9), var(--up)) rotate(12deg); }
  }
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

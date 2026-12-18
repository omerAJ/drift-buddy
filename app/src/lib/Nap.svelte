<script lang="ts">
  // Pause, as the buddy would put it: a nap. A quiet crescent moon; tap it and the faces doze off.
  // Tap again to wake them. It's the same global pause as /drift-buddy:pause.
  import { api } from "./api";

  let { paused, dock = false }: { paused: boolean; dock?: boolean } = $props();

  let busy = false;
  async function toggle() {
    if (busy) return;
    busy = true;
    try {
      await api.setPaused(!paused);
    } finally {
      busy = false;
    }
  }
</script>

<button
  class="nap"
  class:dock
  class:on={paused}
  onclick={toggle}
  title={paused ? "Wake up: start watching again" : "Nap: no recaps or checks until you wake me"}
  aria-label={paused ? "Wake up" : "Nap"}
  aria-pressed={paused}
>
  <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M19.5 14.6A8 8 0 0 1 9.4 4.5a8 8 0 1 0 10.1 10.1z" /></svg>
</button>

<style>
  .nap {
    display: grid; place-items: center; width: 28px; height: 28px; padding: 0; border-radius: 8px;
    background: transparent; color: var(--text-2); transition: background 120ms, color 160ms, scale 120ms;
  }
  .nap:hover { background: var(--surface); color: var(--text); }
  .nap:active { scale: 0.88; }
  svg { width: 14px; height: 14px; fill: none; stroke: currentColor; stroke-width: 2.3; stroke-linejoin: round; transition: fill 200ms, filter 200ms; }
  .nap.on { color: #f3d27a; }
  .nap.on svg { fill: currentColor; }

  /* In the dock: no chip, no circle. Just a small moon by the faces. */
  .dock { width: 40px; height: 26px; border-radius: 13px; color: var(--text-3); }
  .dock:hover { background: transparent; color: #f3d27a; }
  .dock svg { width: 16px; height: 16px; }
  .dock:hover svg, .dock.on svg { filter: drop-shadow(0 0 4px rgba(243, 210, 122, 0.55)); }
</style>

<script lang="ts">
  // A handful of bubbles that float up and pop. Played only right after something you did
  // (sending a steer, a steer landing), never on its own.
  let { count = 7, color = "#7CE0B5", spread = 60, rise = 70 }: { count?: number; color?: string; spread?: number; rise?: number } = $props();

  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const bubbles = $derived(Array.from({ length: calm ? 0 : count }, (_, i) => ({
    x: (Math.random() - 0.5) * spread,
    size: 8 + Math.random() * 10,
    delay: i * 55 + Math.random() * 80,
    rise: rise * (0.7 + Math.random() * 0.6),
    drift: (Math.random() - 0.5) * 18,
  })));
</script>

<span class="bubbles" aria-hidden="true">
  {#each bubbles as b, i (i)}
    <i
      style="--x:{b.x}px; --s:{b.size}px; --d:{b.delay}ms; --r:{-b.rise}px; --w:{b.drift}px; --c:{color}"
    ></i>
  {/each}
</span>

<style>
  .bubbles { position: absolute; left: 50%; top: 58%; width: 0; height: 0; pointer-events: none; z-index: 3; }
  i {
    position: absolute; left: var(--x); top: 0; width: var(--s); height: var(--s); border-radius: 50%;
    border: 2px solid var(--c);
    background: radial-gradient(circle at 32% 30%, rgba(255, 255, 255, 0.75) 0 18%, transparent 24%), color-mix(in srgb, var(--c) 18%, transparent);
    opacity: 0; animation: float 1100ms cubic-bezier(0.25, 0.7, 0.3, 1) var(--d) forwards;
  }
  @keyframes float {
    0% { opacity: 0; transform: translate(0, 0) scale(0.4); }
    15% { opacity: 1; }
    80% { opacity: 1; transform: translate(var(--w), var(--r)) scale(1); }
    100% { opacity: 0; transform: translate(var(--w), calc(var(--r) - 6px)) scale(1.35); }
  }
</style>

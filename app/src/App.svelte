<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { api, label, MOOD, type Session, type View } from "./lib/api";
  import Buddy from "./lib/Buddy.svelte";
  import Face from "./lib/Face.svelte";
  import GridCard from "./lib/GridCard.svelte";
  import Pill from "./lib/Pill.svelte";

  const pinned = new URLSearchParams(location.search).get("session");

  let view = $state<View>({ sessions: [], paused: false, now: Date.now() });
  let currentId = $state<string | null>(pinned);
  let grid = $state(localStorage.getItem("grid") === "1");
  let w = $state(window.innerWidth);
  let h = $state(window.innerHeight);
  let failed = $state(false);

  let sessions = $derived(pinned ? view.sessions.filter((s) => s.id === pinned) : view.sessions);
  let index = $derived(Math.max(0, sessions.findIndex((s) => s.id === currentId)));
  let current = $derived<Session | undefined>(sessions[index]);
  let paused = $derived(view.paused);
  let mode = $derived(w < 140 ? "minimal" : h < 260 ? "compact" : "expanded");
  let wide = $derived(w >= 640);
  let edge = $derived.by(() => {
    if (paused) return "var(--line)";
    const shown = mode === "expanded" && !grid ? (current ? [current] : []) : sessions;
    const hot = shown.find((s) => s.needs_you);
    return hot ? MOOD[hot.shown].color : "var(--line)";
  });
  let counts = $derived.by(() => {
    const need = sessions.filter((s) => s.needs_you).length;
    const asleep = sessions.filter((s) => s.shown === "asleep" || s.shown === "unknown").length;
    return { need, asleep, fine: sessions.length - need - asleep };
  });

  // Grow one size when a session newly needs you. Never pops anything else open.
  let prevNeeds = new Set<string>();
  function maybeGrow(list: Session[]) {
    const needs = new Set(list.filter((s) => s.needs_you).map((s) => s.id));
    const fresh = [...needs].filter((id) => !prevNeeds.has(id));
    prevNeeds = needs;
    if (!fresh.length || view.paused || pinned) return;
    if (mode === "minimal") api.setMode("compact", list.length);
    else if (mode === "compact") {
      currentId = fresh[0];
      api.setMode("expanded", list.length);
    }
  }

  async function refresh() {
    try {
      const v = await api.list();
      view = v;
      failed = false;
      if (!currentId || !v.sessions.some((s) => s.id === currentId)) currentId = v.sessions[0]?.id ?? null;
      maybeGrow(v.sessions);
    } catch {
      failed = true;
    }
  }

  onMount(() => {
    refresh();
    const t = setInterval(refresh, 1000);
    return () => clearInterval(t);
  });

  function go(d: number) {
    if (!sessions.length) return;
    currentId = sessions[(index + d + sessions.length) % sessions.length].id;
  }

  function onKey(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (t && (t.tagName === "TEXTAREA" || t.tagName === "INPUT")) return;
    if (e.key === "ArrowLeft") go(-1);
    if (e.key === "ArrowRight") go(1);
  }

  let wheelAt = 0;
  function onWheel(e: WheelEvent) {
    if (grid || mode !== "expanded" || Math.abs(e.deltaX) < 30 || Math.abs(e.deltaX) < Math.abs(e.deltaY)) return;
    const now = Date.now();
    if (now - wheelAt < 500) return;
    wheelAt = now;
    go(e.deltaX > 0 ? 1 : -1);
  }

  function pick(id: string) {
    currentId = id;
    grid = false;
    localStorage.setItem("grid", "0");
    if (mode !== "expanded") api.setMode("expanded", sessions.length);
  }

  function toggleGrid() {
    grid = !grid;
    localStorage.setItem("grid", grid ? "1" : "0");
    if (grid && w < 600) api.setMode("wide", sessions.length);
  }

  function shrink() {
    api.setMode(mode === "expanded" ? "compact" : "minimal", sessions.length);
  }

  function close() {
    if (pinned) getCurrentWindow().close();
    else api.quit();
  }
</script>

<svelte:window bind:innerWidth={w} bind:innerHeight={h} onkeydown={onKey} />

{#snippet tools(full: boolean)}
  <div class="tools">
    <button class="icon" class:on={paused} onclick={() => api.setPaused(!paused)} title={paused ? "Resume: start watching again" : "Pause: no recaps, no checks"} aria-label={paused ? "Resume" : "Pause"}>
      {#if paused}
        <svg viewBox="0 0 24 24"><path d="M8 5l11 7-11 7z" fill="currentColor" stroke="none" /></svg>
      {:else}
        <svg viewBox="0 0 24 24"><path d="M9 5v14M15 5v14" /></svg>
      {/if}
    </button>
    {#if full && !pinned}
      <button class="icon" onclick={toggleGrid} title={grid ? "One at a time" : "All sessions"} aria-label={grid ? "One at a time" : "All sessions"}>
        {#if grid}<svg viewBox="0 0 24 24"><rect x="6" y="4" width="12" height="16" rx="3" /></svg>
        {:else}<svg viewBox="0 0 24 24"><rect x="4" y="4" width="7" height="7" rx="2" /><rect x="13" y="4" width="7" height="7" rx="2" /><rect x="4" y="13" width="7" height="7" rx="2" /><rect x="13" y="13" width="7" height="7" rx="2" /></svg>{/if}
      </button>
      {#if current && !grid}
        <button class="icon" onclick={() => current && api.popOut(current.id)} title="Pop out into its own window" aria-label="Pop out">
          <svg viewBox="0 0 24 24"><path d="M14 4h6v6M20 4l-8 8M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4" /></svg>
        </button>
      {/if}
    {/if}
    {#if !pinned}
      <button class="icon" onclick={shrink} title="Smaller" aria-label="Smaller">
        <svg viewBox="0 0 24 24"><path d="M5 12h14" /></svg>
      </button>
    {/if}
    <button class="icon" onclick={close} title={pinned ? "Close" : "Close the buddy (drift open brings it back)"} aria-label="Close">
      <svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18" /></svg>
    </button>
  </div>
{/snippet}

<main class="win {mode}" style="--edge:{edge}" onwheel={onWheel}>
  {#if mode === "minimal"}
    <div class="dock" data-tauri-drag-region>
      {#each sessions as s (s.id)}
        <button class="dock-face" onclick={() => pick(s.id)} title="{label(s, sessions)}: {paused ? 'paused' : MOOD[s.shown].word}">
          <Face mood={s.shown} size={40} {paused} ring={s.needs_you && !paused} />
        </button>
      {:else}
        <Face mood="asleep" size={40} />
      {/each}
      <button class="dock-more" onclick={() => api.setMode("compact", sessions.length)} title="Bigger" aria-label="Bigger">
        <svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14" /></svg>
      </button>
    </div>
  {:else if mode === "compact"}
    <header data-tauri-drag-region>
      <span class="title" data-tauri-drag-region>{paused ? "Buddy paused" : counts.need ? `${counts.need} need you` : "All calm"}</span>
      {@render tools(false)}
    </header>
    <div class="pills">
      {#each sessions as s (s.id)}
        <Pill {s} name={label(s, sessions)} now={view.now} {paused} onpick={() => pick(s.id)} />
      {:else}
        <div class="empty-line">No sessions yet. Start Claude Code and say hi.</div>
      {/each}
    </div>
  {:else if grid && !pinned}
    <header data-tauri-drag-region>
      <span class="title big" data-tauri-drag-region>All sessions</span>
      <span class="counts" data-tauri-drag-region>{counts.need} need you · {counts.fine} fine · {counts.asleep} asleep</span>
      {@render tools(true)}
    </header>
    <div class="grid">
      {#each sessions as s (s.id)}
        <GridCard {s} name={label(s, sessions)} now={view.now} {paused} onpick={() => pick(s.id)} />
      {/each}
    </div>
  {:else}
    <div class="strip" data-tauri-drag-region>{@render tools(true)}</div>
    <header class="nav" data-tauri-drag-region>
      {#if sessions.length > 1 && !pinned}
        <button class="arrow" onclick={() => go(-1)} aria-label="Previous session">
          <svg viewBox="0 0 24 24"><path d="M15 6l-6 6 6 6" /></svg>
        </button>
      {/if}
      <div class="where" data-tauri-drag-region>
        <div class="sname" data-tauri-drag-region>
          {current ? label(current, sessions) : "drift buddy"}{sessions.length > 1 && !pinned ? ` · ${index + 1} of ${sessions.length}` : ""}
        </div>
        {#if sessions.length > 1 && !pinned}
          <div class="dots">
            {#each sessions as s, i (s.id)}
              <button class="dot" class:cur={i === index} style="background:{paused ? MOOD.asleep.color : MOOD[s.shown].color}" onclick={() => (currentId = s.id)} aria-label="Session {label(s, sessions)}"></button>
            {/each}
          </div>
        {/if}
      </div>
      {#if sessions.length > 1 && !pinned}
        <button class="arrow" onclick={() => go(1)} aria-label="Next session">
          <svg viewBox="0 0 24 24"><path d="M9 6l6 6-6 6" /></svg>
        </button>
      {/if}
    </header>
    <div class="body">
      {#if current}
        {#key current.id}
          <Buddy s={current} now={view.now} {wide} {paused} />
        {/key}
      {:else}
        <div class="empty">
          <Face mood="asleep" size={96} />
          <div class="word">{failed ? "Can't read my notes" : "No sessions yet"}</div>
          <div class="summary">{failed ? "Something's off with the buddy data. Run `drift setup` again." : "Start Claude Code and say hi. I'll draft the goal from your first message."}</div>
        </div>
      {/if}
    </div>
  {/if}
</main>

<style>
  .win {
    position: fixed; inset: 0; box-sizing: border-box; display: flex; flex-direction: column; gap: 12px;
    background: var(--bg); border: 2px solid var(--edge); border-radius: 26px; overflow: hidden;
    padding: 12px 18px 16px; transition: border-color 400ms ease;
  }
  .win.minimal { padding: 8px 0; border-radius: 32px; align-items: center; }
  .win.compact { padding: 10px 12px 12px; gap: 8px; }
  header { display: flex; align-items: center; gap: 8px; min-height: 32px; }
  .title { flex-grow: 1; font: 12px "JetBrains Mono", monospace; color: var(--text-2); padding-left: 6px; }
  .title.big { flex-grow: 0; font: 700 20px "Bricolage Grotesque", sans-serif; color: var(--text); padding-left: 0; }
  .counts { flex-grow: 1; font-size: 13px; color: var(--text-2); }
  .tools { display: flex; gap: 2px; margin-left: auto; opacity: 0.45; transition: opacity 150ms; }
  .win:hover .tools, .tools:focus-within { opacity: 1; }
  .icon { width: 28px; height: 28px; border-radius: 8px; background: transparent; color: var(--text-2); display: grid; place-items: center; }
  .icon:hover { background: var(--surface); color: var(--text); }
  .icon.on { color: #FFB547; opacity: 1; }
  .icon svg, .arrow svg, .dock-more svg { width: 14px; height: 14px; fill: none; stroke: currentColor; stroke-width: 2.5; stroke-linecap: round; stroke-linejoin: round; }
  .nav { gap: 8px; margin-top: -6px; }
  .strip { display: flex; height: 22px; margin: -6px -8px -4px 0; }
  .strip .icon { width: 24px; height: 22px; }
  .arrow { width: 32px; height: 32px; border-radius: 10px; background: var(--surface); color: var(--text-2); display: grid; place-items: center; flex-shrink: 0; }
  .where { flex-grow: 1; display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 0; }
  .sname { font: 12px "JetBrains Mono", monospace; color: var(--text-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 100%; }
  .dots { display: flex; gap: 5px; }
  .dot { width: 6px; height: 6px; border-radius: 3px; padding: 0; opacity: 0.8; }
  .dot.cur { width: 16px; opacity: 1; }
  .body { flex-grow: 1; overflow-y: auto; overflow-x: hidden; margin: 0 -6px; padding: 0 6px; }
  .pills { display: flex; flex-direction: column; gap: 8px; overflow-y: auto; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: 12px; overflow-y: auto; align-content: start; }
  .dock { display: flex; flex-direction: column; align-items: center; gap: 8px; height: 100%; width: 100%; overflow-y: auto; padding-top: 8px; box-sizing: border-box; }
  .dock-face { background: none; padding: 0; border-radius: 40%; }
  .dock-more { width: 28px; height: 28px; border-radius: 14px; background: var(--surface); color: var(--text-3); display: grid; place-items: center; margin-top: auto; flex-shrink: 0; }
  .empty { display: flex; flex-direction: column; align-items: center; text-align: center; gap: 10px; padding-top: 18%; }
  .empty .word { font: 700 24px "Bricolage Grotesque", sans-serif; color: var(--text-2); }
  .empty .summary { font-size: 14px; color: var(--text-2); max-width: 280px; line-height: 1.4; }
  .empty-line { font-size: 13px; color: var(--text-2); padding: 8px; }
</style>

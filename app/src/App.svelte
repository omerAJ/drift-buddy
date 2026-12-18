<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount, tick, untrack } from "svelte";
  import { fade, fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { api, label, MOOD, type Anchor, type Session, type View } from "./lib/api";
  import Buddy from "./lib/Buddy.svelte";
  import Face from "./lib/Face.svelte";
  import GridCard from "./lib/GridCard.svelte";
  import Nap from "./lib/Nap.svelte";
  import Pill from "./lib/Pill.svelte";

  const win = getCurrentWindow();
  const pinned = new URLSearchParams(location.search).get("session");
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;

  // What you see is the card. Around it sits a thin transparent margin for its shadow and the
  // resize grip, and the window always settles to exactly card + margin: no blank space, ever.
  const M = 10;
  const MORPH_MS = 260;

  type Layout = "dock" | "list" | "portrait" | "wide" | "grid";
  type Big = "portrait" | "wide";
  const SPEC: Record<Layout, { min: number; max: number; def: number; pad: [number, number, number]; gap: number }> = {
    dock: { min: 72, max: 72, def: 72, pad: [12, 0, 12], gap: 0 },
    list: { min: 200, max: 480, def: 360, pad: [10, 12, 12], gap: 8 },
    portrait: { min: 340, max: 560, def: 390, pad: [10, 18, 16], gap: 10 },
    wide: { min: 620, max: 1040, def: 880, pad: [12, 18, 18], gap: 12 },
    grid: { min: 520, max: 1040, def: 760, pad: [12, 18, 18], gap: 12 },
  };
  const LAYOUTS = Object.keys(SPEC) as Layout[];

  const key = (k: string) => (pinned ? `pin.${k}` : k);
  function load<T>(k: string, fallback: T): T {
    try {
      const v = localStorage.getItem(key(k));
      return v ? (JSON.parse(v) as T) : fallback;
    } catch {
      return fallback;
    }
  }
  const save = (k: string, v: unknown) => localStorage.setItem(key(k), JSON.stringify(v));
  const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
  /** Next frame, or a moment later if frames are paused (hidden windows don't get them). */
  const frame = () =>
    new Promise((r) => {
      requestAnimationFrame(() => r(null));
      setTimeout(() => r(null), 50);
    });
  /** Soft give past a limit: the further you pull, the less it moves (tops out at 40px). */
  const give = (x: number) => (x <= 0 ? 0 : 40 * (1 - 1 / (1 + x / 140)));

  // --- data -------------------------------------------------------------------------------
  let view = $state<View>({ sessions: [], paused: false, now: Date.now() });
  let currentId = $state<string | null>(pinned);
  let failed = $state(false);
  let dir = $state(1);

  let sessions = $derived(pinned ? view.sessions.filter((s) => s.id === pinned) : view.sessions);
  let index = $derived(Math.max(0, sessions.findIndex((s) => s.id === currentId)));
  let current = $derived<Session | undefined>(sessions[index]);
  let paused = $derived(view.paused);
  let counts = $derived.by(() => {
    const need = sessions.filter((s) => s.needs_you).length;
    const asleep = sessions.filter((s) => s.shown === "asleep" || s.shown === "unknown").length;
    return { need, asleep, fine: sessions.length - need - asleep };
  });

  // --- size -------------------------------------------------------------------------------
  const savedLayout = load<Layout>("layout", "portrait");
  let layout = $state<Layout>(LAYOUTS.includes(savedLayout) && !(pinned && savedLayout === "grid") ? savedLayout : "portrait");
  let lastBig = $state<Big>(load("big", "portrait"));
  let widths = $state<Record<Layout, number>>({
    ...(Object.fromEntries(LAYOUTS.map((l) => [l, SPEC[l].def])) as Record<Layout, number>),
    ...load("widths", {}),
  });
  let caps = $state<Partial<Record<Layout, number>>>(load("caps", {}));

  let winW = $state(window.innerWidth);
  let winH = $state(window.innerHeight);
  let headH = $state(0);
  let headEl: HTMLElement | undefined = $state();
  let bodyEl: HTMLElement | undefined = $state();
  let bodyH = $state(0);
  let anchor = $state<Anchor>({ right: true, bottom: true });
  /** hidden → in (pop in) → idle; a layout switch goes idle → out → in → idle. */
  let phase = $state<"hidden" | "idle" | "out" | "in">("hidden");
  let resizing = $state(false);
  let held = $state(false);
  let landing = $state(false);
  let tilt = $state(0);

  let spec = $derived(SPEC[layout]);
  let contentH = $derived(spec.pad[0] + headH + (headH ? spec.gap : 0) + bodyH + spec.pad[2] + 4);
  let availW = $derived(winW - 2 * M);
  let availH = $derived(winH - 2 * M);
  let maxH = $derived(Math.max(120, screen.availHeight - 2 * M));
  let restW = $derived(clamp(widths[layout], spec.min, spec.max));
  let restH = $derived(Math.max(60, Math.min(contentH, caps[layout] ?? Infinity, maxH)));
  // While you drag an edge the card follows your hand, with a little give past its limits.
  let cardW = $derived(resizing ? clamp(availW, spec.min, spec.max) + give(availW - spec.max) : restW);
  let cardH = $derived(resizing ? (availH >= contentH ? contentH + give(availH - contentH) : Math.max(60, availH)) : restH);
  /** Scroll only when the card is genuinely shorter than what it holds (never during a drag). */
  let scrolls = $derived(!resizing && restH < contentH - 1);
  let atEnd = $state(false);

  let edge = $derived.by(() => {
    if (paused) return "var(--line)";
    const shown = layout === "portrait" || layout === "wide" ? (current ? [current] : []) : sessions;
    const hot = shown.find((s) => s.needs_you);
    return hot ? MOOD[hot.shown].color : "var(--line)";
  });

  // --- keeping the window the size of the card ----------------------------------------------
  let ownUntil = 0;
  let lastGeo = 0;
  let syncTimer: ReturnType<typeof setTimeout> | undefined;
  let syncToken = 0;

  async function fit(w: number, h: number) {
    ownUntil = Date.now() + 450;
    try {
      await api.fitWindow(Math.round(w), Math.round(h), anchor);
    } catch {
      /* the window stays as it is */
    }
  }

  $effect(() => {
    const tw = Math.round(cardW + 2 * M);
    const th = Math.round(cardH + 2 * M);
    if (phase !== "idle" || resizing || held) return;
    untrack(() => {
      clearTimeout(syncTimer);
      syncTimer = setTimeout(() => sync(tw, th), 20);
    });
  });

  async function sync(tw: number, th: number) {
    const token = ++syncToken;
    const cw = window.innerWidth;
    const ch = window.innerHeight;
    if (Math.abs(tw - cw) <= 1 && Math.abs(th - ch) <= 1) return;
    // Growing: make room first, then the card grows into it. Shrinking: the card shrinks first.
    if (tw > cw + 1 || th > ch + 1) await fit(Math.max(tw, cw), Math.max(th, ch));
    await wait(MORPH_MS + 30);
    if (token !== syncToken || resizing || held || phase !== "idle") return;
    await fit(tw, th);
  }

  /** Resolves when the mouse button comes up: asks the OS, or waits for things to go quiet. */
  async function released(): Promise<void> {
    const start = Date.now();
    for (;;) {
      await wait(35);
      let down: boolean | null = null;
      try {
        down = await api.pointerHeld();
      } catch {
        down = null;
      }
      if (down === false) return;
      if (down === null && Date.now() - lastGeo > 350 && Date.now() - start > 300) return;
      if (Date.now() - start > 120_000) return;
    }
  }

  // --- resizing by hand ---------------------------------------------------------------------
  let startLayout: Layout = "portrait";
  const bigFor = (w: number): Big => (w > 640 ? "wide" : "portrait");

  /** Which layout fits the space you're making. Each one holds on until you're clearly past it. */
  function nextLayout(cur: Layout, w: number, h: number): Layout {
    switch (cur) {
      case "dock":
        return w >= 200 ? "list" : "dock";
      case "list":
        if (w < 170) return "dock";
        if (w > 520) return wantsGrid() ? "grid" : bigFor(w);
        if (w >= 340 && h > contentH + 90) return wantsGrid() && w >= SPEC.grid.min ? "grid" : bigFor(w);
        return "list";
      case "portrait":
        if (w < 320 || h < 230) return w < 170 ? "dock" : "list";
        return w > 640 ? "wide" : "portrait";
      case "wide":
        if (h < 230) return "list";
        if (w < 600) return w < 320 ? "list" : "portrait";
        return "wide";
      case "grid":
        if (w < 480 || h < 200) return w < 170 ? "dock" : "list";
        return "grid";
    }
  }
  const wantsGrid = () => !pinned && load("grid", false);

  function onWinResize() {
    winW = window.innerWidth;
    winH = window.innerHeight;
    lastGeo = Date.now();
    if (resizing) {
      const next = nextLayout(layout, availW, availH);
      if (next !== layout) layout = next;
      return;
    }
    if (Date.now() < ownUntil || phase !== "idle" || held) return;
    resizing = true;
    startLayout = layout;
    // Until a move says otherwise, the right and bottom edges are the ones being pulled.
    startPos = { ...pos };
    anchor = { right: false, bottom: false };
    clearTimeout(syncTimer);
    syncToken++;
    released().then(endResize);
  }

  function endResize() {
    const L = layout;
    const s = SPEC[L];
    widths[L] = clamp(availW, s.min, s.max);
    if (L !== startLayout || availH >= contentH - 8) delete caps[L];
    else caps[L] = Math.max(120, availH);
    if (L === "portrait" || L === "wide") lastBig = L;
    persist();
    resizing = false;
    // The trim keeps the edges you didn't touch; after it, grow from the screen corner again.
    setTimeout(async () => {
      if (resizing || held || phase !== "idle") return;
      try {
        anchor = await api.anchor();
      } catch {
        /* keep */
      }
    }, MORPH_MS + 500);
  }

  function persist() {
    save("layout", layout);
    save("widths", widths);
    save("caps", caps);
    save("big", lastBig);
  }

  /** A deliberate switch (a click): fade out, resize while invisible, pop back in from the corner. */
  async function morph(next: Layout) {
    if (phase !== "idle" || resizing) {
      layout = next;
      persist();
      return;
    }
    if (next === layout) return;
    phase = "out";
    await wait(calm ? 0 : 120);
    layout = next;
    persist();
    await tick();
    measure();
    await fit(restW + 2 * M, restH + 2 * M);
    await frame();
    phase = "in";
    await wait(calm ? 0 : 380);
    if (phase === "in") phase = "idle";
  }

  /** Read the content's natural size right now. Layout works even while the window is hidden,
   *  when resize observers and animation frames are paused. */
  function measure() {
    headH = headEl?.offsetHeight ?? 0;
    bodyH = bodyEl?.offsetHeight ?? 0;
  }

  // --- moving -------------------------------------------------------------------------------
  const NO_DRAG = "button:not([data-drag]), a, input, textarea, select, label, [contenteditable], .grip";
  let swallowClick = false;

  function onPointerDown(e: PointerEvent) {
    if (e.button !== 0 || phase === "hidden" || resizing) return;
    const t = e.target as HTMLElement;
    if (t.closest(NO_DRAG)) return;
    const sc = t.closest(".scroller") as HTMLElement | null;
    if (sc && e.clientX >= sc.getBoundingClientRect().left + sc.clientWidth) return; // its scrollbar
    if (t.closest("[data-drag]")) {
      // Faces, pills and cards: a click opens them, a drag moves the buddy.
      const x0 = e.clientX;
      const y0 = e.clientY;
      const move = (m: PointerEvent) => {
        if (Math.hypot(m.clientX - x0, m.clientY - y0) < 4) return;
        done();
        swallowClick = true;
        setTimeout(() => (swallowClick = false), 400);
        drag();
      };
      const done = () => {
        removeEventListener("pointermove", move);
        removeEventListener("pointerup", done);
      };
      addEventListener("pointermove", move);
      addEventListener("pointerup", done);
      return;
    }
    e.preventDefault();
    drag();
  }

  function onClickCapture(e: MouseEvent) {
    if (swallowClick) {
      e.stopPropagation();
      e.preventDefault();
      swallowClick = false;
    }
  }

  async function drag() {
    held = true;
    clearTimeout(syncTimer);
    syncToken++;
    moved = { x: NaN, t: 0 };
    try {
      await win.startDragging();
    } catch {
      /* nothing to drag */
    }
    await released();
    held = false;
    if (!calm) {
      landing = true;
      setTimeout(() => (landing = false), 460);
    }
    try {
      anchor = await api.settle();
    } catch {
      /* stays where it was dropped */
    }
  }

  // The faces lean into the motion while you carry the buddy, then swing back.
  let moved = { x: NaN, t: 0 };
  let lean = 0;
  let leanV = 0;
  let raf = 0;
  /** Where the window is (physical px), and where it was when a resize began. */
  let pos = { x: NaN, y: NaN };
  let startPos = { x: NaN, y: NaN };
  function onMoved(x: number, y: number) {
    lastGeo = Date.now();
    pos = { x, y };
    if (resizing) {
      // A move during a resize means the left or top edge is the one being pulled:
      // keep the card glued to the opposite, still edge.
      const right = !Number.isNaN(startPos.x) && x !== startPos.x;
      const bottom = !Number.isNaN(startPos.y) && y !== startPos.y;
      if (right !== anchor.right || bottom !== anchor.bottom) anchor = { right, bottom };
      return;
    }
    if (!held || calm) return;
    const t = performance.now();
    if (!Number.isNaN(moved.x)) {
      const v = (x - moved.x) / Math.max(8, t - moved.t);
      lean = clamp(-v * 7, -14, 14);
    }
    moved = { x, t };
    if (!raf) raf = requestAnimationFrame(swing);
  }
  function swing() {
    if (performance.now() - moved.t > 70) lean *= 0.75;
    leanV = (leanV + (lean - tilt) * 0.2) * 0.7;
    tilt += leanV;
    if (!held && Math.abs(tilt) < 0.05 && Math.abs(leanV) < 0.05 && Math.abs(lean) < 0.05) {
      tilt = 0;
      raf = 0;
      return;
    }
    raf = requestAnimationFrame(swing);
  }

  // --- the dock's moon ------------------------------------------------------------------------
  // Out while you hover (after a beat, so passing over doesn't flicker), while a key has focus
  // in the dock, and while napping (so you can see why the faces sleep, and wake them).
  let hovering = $state(false);
  let focused = $state(false);
  let hoverTimer: ReturnType<typeof setTimeout> | undefined;
  function hover(on: boolean) {
    clearTimeout(hoverTimer);
    hoverTimer = setTimeout(() => (hovering = on), on ? 140 : 650);
  }
  let moonOut = $derived(layout === "dock" && (hovering || focused || paused));

  // --- switching -----------------------------------------------------------------------------
  // Grow one size when a session newly needs you. Never pops anything else open.
  let prevNeeds = new Set<string>();
  function maybeGrow(list: Session[]) {
    const needs = new Set(list.filter((s) => s.needs_you).map((s) => s.id));
    const fresh = [...needs].filter((id) => !prevNeeds.has(id));
    prevNeeds = needs;
    if (!fresh.length || view.paused || pinned || resizing || held || phase !== "idle") return;
    if (layout === "dock") morph("list");
    else if (layout === "list") {
      currentId = fresh[0];
      morph(lastBig);
    }
  }

  // A popped-out buddy goes away with its chat (terminal closed, /clear, another chat resumed).
  let missing = 0;

  async function refresh() {
    try {
      const v = await api.list();
      view = v;
      failed = false;
      if (pinned) {
        missing = v.sessions.some((s) => s.id === pinned) ? 0 : missing + 1;
        if (missing >= 3) win.close();
      }
      if (!currentId || !v.sessions.some((s) => s.id === currentId)) currentId = v.sessions[0]?.id ?? null;
      maybeGrow(v.sessions);
    } catch {
      failed = true;
    }
  }

  function go(d: number) {
    if (sessions.length < 2) return;
    dir = d;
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
    if (!(layout === "portrait" || layout === "wide") || Math.abs(e.deltaX) < 30 || Math.abs(e.deltaX) < Math.abs(e.deltaY)) return;
    const now = Date.now();
    if (now - wheelAt < 500) return;
    wheelAt = now;
    go(e.deltaX > 0 ? 1 : -1);
  }

  /** Open one session big. */
  function pick(id: string) {
    dir = sessions.findIndex((s) => s.id === id) >= index ? 1 : -1;
    currentId = id;
    if (!pinned) save("grid", false);
    morph(lastBig);
  }

  function toggleGrid() {
    const on = layout !== "grid";
    save("grid", on);
    morph(on ? "grid" : lastBig);
  }

  function smaller() {
    morph(layout === "list" ? "dock" : "list");
  }

  async function close() {
    phase = "out";
    await wait(calm ? 0 : 140);
    if (pinned) win.close();
    else api.quit();
  }

  const GRIPS = [
    ["n", "North"], ["s", "South"], ["e", "East"], ["w", "West"],
    ["ne", "NorthEast"], ["nw", "NorthWest"], ["se", "SouthEast"], ["sw", "SouthWest"],
  ] as const;
  function grip(e: PointerEvent, d: (typeof GRIPS)[number][1]) {
    if (e.button !== 0) return;
    e.preventDefault();
    win.startResizeDragging(d).catch(() => {});
  }

  onMount(() => {
    let stop = false;
    let unlisten: (() => void) | undefined;
    win.onMoved(({ payload }) => onMoved(payload.x, payload.y)).then((u) => (stop ? u() : (unlisten = u)));
    win.outerPosition().then((p) => (pos = { x: p.x, y: p.y })).catch(() => {});
    (async () => {
      await refresh();
      try {
        anchor = await api.anchor();
      } catch {
        /* bottom-right */
      }
      await tick();
      await Promise.race([document.fonts?.ready, wait(400)]);
      measure();
      await fit(restW + 2 * M, restH + 2 * M);
      await wait(40);
      await api.ready().catch(() => {});
      await frame();
      phase = "in";
      await wait(calm ? 0 : 380);
      if (phase === "in") phase = "idle";
    })();
    const t = setInterval(refresh, 1000);
    return () => {
      stop = true;
      unlisten?.();
      clearInterval(t);
    };
  });
</script>

<svelte:window onresize={onWinResize} onkeydown={onKey} onclickcapture={onClickCapture} />

{#snippet tools(full: boolean)}
  <div class="tools">
    <Nap {paused} />
    {#if full && !pinned}
      <button class="icon" onclick={toggleGrid} title={layout === "grid" ? "One at a time" : "All sessions"} aria-label={layout === "grid" ? "One at a time" : "All sessions"}>
        {#if layout === "grid"}<svg viewBox="0 0 24 24"><rect x="6" y="4" width="12" height="16" rx="3" /></svg>
        {:else}<svg viewBox="0 0 24 24"><rect x="4" y="4" width="7" height="7" rx="2" /><rect x="13" y="4" width="7" height="7" rx="2" /><rect x="4" y="13" width="7" height="7" rx="2" /><rect x="13" y="13" width="7" height="7" rx="2" /></svg>{/if}
      </button>
      {#if current && layout !== "grid"}
        <button class="icon" onclick={() => current && api.popOut(current.id)} title="Pop out into its own window" aria-label="Pop out">
          <svg viewBox="0 0 24 24"><path d="M14 4h6v6M20 4l-8 8M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4" /></svg>
        </button>
      {/if}
    {/if}
    <button class="icon" onclick={smaller} title="Smaller" aria-label="Smaller">
      <svg viewBox="0 0 24 24"><path d="M5 12h14" /></svg>
    </button>
    <button class="icon" onclick={close} title={pinned ? "Close" : "Close the buddy (/drift-buddy:open brings it back)"} aria-label="Close">
      <svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18" /></svg>
    </button>
  </div>
{/snippet}

<div
  class="frame"
  class:still={resizing || phase !== "idle"}
  style="width:{cardW + 2 * M}px; height:{cardH + 2 * M}px; {anchor.right ? 'right' : 'left'}:0; {anchor.bottom ? 'bottom' : 'top'}:0;"
>
  {#each GRIPS as [cls, d] (cls)}
    <div class="grip {cls}" onpointerdown={(e) => grip(e, d)} aria-hidden="true"></div>
  {/each}

  <main
    class="card is-{layout}"
    class:held
    class:landing
    class:out={phase === "out"}
    class:in={phase === "in"}
    class:hidden={phase === "hidden"}
    style="--edge:{edge}; --tilt:{tilt}deg; --pt:{spec.pad[0]}px; --px:{spec.pad[1]}px; --pb:{spec.pad[2]}px; --gap:{spec.gap}px; transform-origin:{anchor.right ? 'right' : 'left'} {anchor.bottom ? 'bottom' : 'top'};"
    onpointerdown={onPointerDown}
    onpointerenter={() => hover(true)}
    onpointerleave={() => hover(false)}
    onfocusin={(e) => (focused = (e.target as HTMLElement).matches(":focus-visible"))}
    onfocusout={() => (focused = false)}
    onwheel={onWheel}
  >
    {#if layout !== "dock"}
      <header bind:this={headEl} bind:clientHeight={headH}>
        {#if layout === "list"}
          <div class="bar">
            <span class="title">{paused ? "Napping" : counts.need ? `${counts.need} need${counts.need === 1 ? "s" : ""} you` : sessions.length ? "All calm" : "No chats open"}</span>
            {@render tools(false)}
          </div>
        {:else if layout === "grid"}
          <div class="bar">
            <span class="title big">All sessions</span>
            <span class="counts">{counts.need} need you · {counts.fine} fine · {counts.asleep} asleep</span>
            {@render tools(true)}
          </div>
        {:else}
          <div class="strip">{@render tools(true)}</div>
          <div class="nav">
            {#if sessions.length > 1 && !pinned}
              <button class="arrow" onclick={() => go(-1)} aria-label="Previous session">
                <svg viewBox="0 0 24 24"><path d="M15 6l-6 6 6 6" /></svg>
              </button>
            {/if}
            <div class="where">
              <div class="sname">
                {current ? label(current, sessions) : "drift buddy"}{sessions.length > 1 && !pinned ? ` · ${index + 1} of ${sessions.length}` : ""}
              </div>
              {#if sessions.length > 1 && !pinned}
                <div class="dots">
                  {#each sessions as s, i (s.id)}
                    <button class="dot" class:cur={i === index} style="background:{paused ? MOOD.asleep.color : MOOD[s.shown].color}" onclick={() => { dir = i >= index ? 1 : -1; currentId = s.id; }} aria-label="Session {label(s, sessions)}"></button>
                  {/each}
                </div>
              {/if}
            </div>
            {#if sessions.length > 1 && !pinned}
              <button class="arrow" onclick={() => go(1)} aria-label="Next session">
                <svg viewBox="0 0 24 24"><path d="M9 6l6 6-6 6" /></svg>
              </button>
            {/if}
          </div>
        {/if}
      </header>
    {:else}
      <span class="nohead" bind:this={headEl} bind:clientHeight={headH}></span>
    {/if}

    <div
      class="scroller"
      class:fade={scrolls && !atEnd}
      class:pin-end={layout === "dock" && anchor.bottom}
      style="overflow-y:{scrolls ? 'auto' : 'hidden'}"
      onscroll={(e) => {
        const el = e.currentTarget;
        atEnd = el.scrollTop + el.clientHeight >= el.scrollHeight - 4;
      }}
    >
      <div class="body" bind:this={bodyEl} bind:clientHeight={bodyH}>
        {#key layout}
          <div class="layout" in:fade={{ duration: resizing && !calm ? 140 : 0 }}>
            {#if layout === "dock"}
              <!-- Just faces. Hover and the moon slides out on the side away from the screen edge,
                   so the faces never move under your mouse. While napping it stays out. -->
              <div class="dock">
                {#if moonOut && anchor.bottom}
                  <div class="moon" in:fade={{ duration: calm ? 0 : 160, delay: calm ? 0 : 90 }}><Nap {paused} dock /></div>
                {/if}
                {#each sessions as s, i (s.id)}
                  <button class="dock-face" data-drag onclick={() => pick(s.id)} title="{label(s, sessions)}: {paused ? 'napping' : MOOD[s.shown].word}. Click to open">
                    <!-- They doze off one after another, nearest the moon first. -->
                    <Face mood={s.shown} size={40} {paused} lag={(anchor.bottom ? i : sessions.length - 1 - i) * 130} ring={s.needs_you && !paused} />
                  </button>
                {:else}
                  <button class="dock-face" data-drag onclick={() => morph(lastBig)} title="No chats open. Click to open">
                    <Face mood="asleep" size={40} {paused} />
                  </button>
                {/each}
                {#if moonOut && !anchor.bottom}
                  <div class="moon" in:fade={{ duration: calm ? 0 : 160, delay: calm ? 0 : 90 }}><Nap {paused} dock /></div>
                {/if}
              </div>
            {:else if layout === "list"}
              <div class="pills">
                {#each sessions as s (s.id)}
                  <Pill {s} name={label(s, sessions)} now={view.now} {paused} onpick={() => pick(s.id)} />
                {:else}
                  <div class="empty-line">Start Claude Code and say hi.</div>
                {/each}
              </div>
            {:else if layout === "grid"}
              <div class="grid">
                {#each sessions as s (s.id)}
                  <GridCard {s} name={label(s, sessions)} now={view.now} {paused} onpick={() => pick(s.id)} />
                {:else}
                  <div class="empty-line">No chats open. Start Claude Code and say hi.</div>
                {/each}
              </div>
            {:else if current}
              {#key current.id}
                <div in:fly={{ x: calm ? 0 : dir * 28, duration: calm ? 0 : 240, easing: cubicOut }}>
                  <Buddy s={current} now={view.now} wide={layout === "wide"} {paused} />
                </div>
              {/key}
            {:else}
              <div class="empty">
                <Face mood="asleep" size={84} />
                <div class="word">{failed ? "Can't read my notes" : "No chats open"}</div>
                <div class="summary">{failed ? "Something's off with the buddy data. Run `drift setup` again." : "Start Claude Code and say hi. I'll draft the goal from your first message."}</div>
              </div>
            {/if}
          </div>
        {/key}
      </div>
    </div>
  </main>
</div>

<style>
  .frame {
    position: fixed;
    transition: width 260ms cubic-bezier(0.2, 0.8, 0.2, 1), height 260ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .frame.still { transition: none; }

  .grip { position: absolute; z-index: 5; }
  .grip.n, .grip.s { left: 18px; right: 18px; height: 10px; cursor: ns-resize; }
  .grip.e, .grip.w { top: 18px; bottom: 18px; width: 10px; cursor: ew-resize; }
  .grip.n { top: 0; } .grip.s { bottom: 0; } .grip.e { right: 0; } .grip.w { left: 0; }
  .grip.ne, .grip.nw, .grip.se, .grip.sw { width: 18px; height: 18px; }
  .grip.ne { top: 0; right: 0; cursor: nesw-resize; } .grip.sw { bottom: 0; left: 0; cursor: nesw-resize; }
  .grip.nw { top: 0; left: 0; cursor: nwse-resize; } .grip.se { bottom: 0; right: 0; cursor: nwse-resize; }

  .card {
    position: absolute; inset: 10px; box-sizing: border-box; display: flex; flex-direction: column; gap: var(--gap);
    padding: var(--pt) var(--px) var(--pb); background: var(--bg); border: 2px solid var(--edge); border-radius: 24px;
    overflow: hidden; container-type: inline-size;
    box-shadow: 0 3px 8px -2px rgba(0, 0, 0, 0.55);
    transition: border-color 400ms ease, box-shadow 200ms ease, scale 200ms ease, opacity 120ms ease-in, transform 120ms ease-in;
  }
  .card.is-dock { border-radius: 30px; }
  .card.hidden { opacity: 0; }
  .card.out { opacity: 0; transform: scale(0.94); }
  .card.in { animation: pop 380ms both; }
  .card.held { scale: 1.012; box-shadow: 0 6px 10px -3px rgba(0, 0, 0, 0.7); }
  .card.landing { animation: land 440ms; }
  @keyframes pop {
    0% { opacity: 0; transform: scale(0.9); }
    35% { opacity: 1; }
    100% { opacity: 1; transform: scale(1); }
  }
  .card.in { animation-timing-function: linear(0, 0.18 7%, 0.52 17%, 0.84 29%, 1.02 41%, 1.05 50%, 1.03 60%, 1 74%, 0.997 86%, 1); }
  @keyframes land {
    0% { scale: 1.012; }
    30% { scale: 1.02 0.975; }
    60% { scale: 0.994 1.008; }
    100% { scale: 1; }
  }

  header { flex-shrink: 0; display: flex; flex-direction: column; }
  .nohead { display: none; }
  .bar { display: flex; align-items: center; gap: 8px; min-height: 32px; }
  .title { flex-grow: 1; font: 12px "JetBrains Mono", monospace; color: var(--text-2); padding-left: 6px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .title.big { flex-grow: 0; font: 700 20px "Bricolage Grotesque", sans-serif; color: var(--text); padding-left: 0; }
  .counts { flex-grow: 1; font-size: 13px; color: var(--text-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tools { display: flex; gap: 2px; margin-left: auto; opacity: 0.5; transition: opacity 150ms; flex-shrink: 0; }
  .card:hover .tools, .tools:focus-within { opacity: 1; }
  .icon { width: 28px; height: 28px; border-radius: 8px; background: transparent; color: var(--text-2); display: grid; place-items: center; transition: background 120ms, color 120ms, scale 120ms; }
  .icon:hover { background: var(--surface); color: var(--text); }
  .icon:active { scale: 0.88; }
  .icon.on { color: #ffb547; opacity: 1; }
  .icon svg, .arrow svg { width: 14px; height: 14px; fill: none; stroke: currentColor; stroke-width: 2.5; stroke-linecap: round; stroke-linejoin: round; }
  .strip { display: flex; height: 24px; margin: -2px -8px 0 0; }
  .strip .icon, .strip :global(.nap) { width: 26px; height: 24px; }
  .nav { display: flex; align-items: center; gap: 8px; min-height: 34px; }
  .arrow { width: 32px; height: 32px; border-radius: 10px; background: var(--surface); color: var(--text-2); display: grid; place-items: center; flex-shrink: 0; transition: background 120ms, scale 120ms; }
  .arrow:hover { background: var(--raised); color: var(--text); }
  .arrow:active { scale: 0.9; }
  .where { flex-grow: 1; display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 0; }
  .sname { font: 12px "JetBrains Mono", monospace; color: var(--text-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 100%; }
  .dots { display: flex; gap: 5px; }
  .dot { width: 6px; height: 6px; border-radius: 3px; padding: 0; opacity: 0.75; transition: width 220ms cubic-bezier(0.2, 0.8, 0.2, 1), opacity 200ms; }
  .dot.cur { width: 16px; opacity: 1; }

  .scroller { flex: 1 1 auto; min-height: 0; overflow-y: auto; overflow-x: hidden; margin: 0 -6px; padding: 0 6px; }
  /* More below: let the content fade out instead of being cut off. */
  .scroller.fade { mask-image: linear-gradient(to bottom, #000 calc(100% - 36px), transparent); }
  .pills { display: flex; flex-direction: column; gap: 8px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 12px; }
  .dock { display: flex; flex-direction: column; align-items: center; gap: 10px; }
  .dock-face { background: none; padding: 0; border-radius: 40%; transition: scale 160ms cubic-bezier(0.3, 1.6, 0.5, 1); }
  .dock-face:hover { scale: 1.08; }
  .dock-face:active { scale: 0.94; }
  .moon { display: flex; justify-content: center; margin: -3px 0; }
  /* Growing upward (buddy near the bottom of the screen): keep the faces pinned to the bottom so
     the moon is uncovered above them instead of pushing them down. */
  .scroller.pin-end { display: flex; flex-direction: column; justify-content: flex-end; }
  .empty { display: flex; flex-direction: column; align-items: center; text-align: center; gap: 10px; padding: 18px 0 8px; }
  .empty .word { font: 700 24px "Bricolage Grotesque", sans-serif; color: var(--text-2); }
  .empty .summary { font-size: 14px; color: var(--text-2); max-width: 280px; line-height: 1.4; }
  .empty-line { font-size: 13px; color: var(--text-2); padding: 6px 8px; }

  @media (prefers-reduced-motion: reduce) {
    .frame, .card, .dock-face, .dot { transition: none; }
    .card.in, .card.landing { animation: none; }
    .card.held { scale: 1; }
  }
</style>

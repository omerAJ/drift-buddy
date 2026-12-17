<script module lang="ts">
  /** Steers we already celebrated, so a burst plays once even as the view re-renders. */
  const celebrated = new Set<string>();
</script>

<script lang="ts">
  import { ago, api, doingWhy, MOOD, note, type Session } from "./api";
  import Bubbles from "./Bubbles.svelte";
  import Face from "./Face.svelte";
  import GoalCard from "./GoalCard.svelte";
  import SteerBox from "./SteerBox.svelte";
  import Tether from "./Tether.svelte";

  let { s, now, wide = false, paused = false }: { s: Session; now: number; wide?: boolean; paused?: boolean } = $props();

  let m = $derived(paused ? MOOD.asleep : MOOD[s.shown]);

  // Your steer landed and Claude is back on goal: a small burst of bubbles from the face.
  let party = $state(false);
  $effect(() => {
    const st = s.steer;
    if (!st || !st.rechecked_at || st.mood_after !== "on_goal" || celebrated.has(st.id)) return;
    celebrated.add(st.id);
    if (Date.now() - st.rechecked_at > 15_000) return;
    party = true;
    setTimeout(() => (party = false), 1800);
  });
  let word = $derived(paused ? "Paused" : m.word);
  let summary = $derived(paused ? "Not watching. Resume when you want me back." : note(s, now));
  let dw = $derived(doingWhy(s));
  let take = $derived(s.recap?.doing || dw.doing);
  let showTag = $derived(s.side_quest_turns > 0 && (s.shown === "exploring" || s.shown === "drifting"));
  let meta = $derived.by(() => {
    if (s.checking) return "checking…";
    if (!s.checked_at) return s.goal ? "first check in a turn or two" : "";
    const sure = s.verdict?.sure ? ` · ${s.verdict.sure}` : "";
    return `${ago(s.checked_at, now)}${sure}`;
  });
  let why = $derived(s.goal ? (dw.why || (s.recap_missed ? "none given" : "")) : "");
  let seen = $derived(
    [s.seen_shown, s.recap_missed ? "last recap skipped" : ""].filter(Boolean).join(" · "),
  );
</script>

{#snippet moodBlock(size: number, center: boolean)}
  <div class="mood" class:center>
    <span class="face-wrap">
      <Face mood={s.shown} {size} {paused} />
      {#if party}<Bubbles count={10} color={MOOD.on_goal.color} spread={size * 1.4} rise={size * 0.85} />{/if}
    </span>
    <div class="words">
      <div class="word" style="color:{m.color}">{word}</div>
      <div class="summary">{summary}</div>
      {#if !center}
        <div class="meta">
          {#if meta}<span>{meta}</span>{/if}
          {#if s.needs_you && !paused}<button class="small" onclick={() => api.notDrift(s.id)}>Not drift</button>{/if}
        </div>
      {/if}
    </div>
  </div>
{/snippet}

{#snippet claudeCard()}
  <div class="card claude" style="border-color:{m.color}">
    <div class="head">
      <span class="label">Claude is…</span>
      {#if showTag}<span class="tag" style="background:{m.color}">side quest · {s.side_quest_turns} turns</span>{/if}
    </div>
    {#if take}
      <div class="take">“{take}”</div>
    {:else}
      <div class="sub">No recap yet. Claude writes one every few turns.</div>
    {/if}
    {#if seen}<div class="sub"><span class="dim">Seen:</span> {seen}</div>{/if}
  </div>
{/snippet}

{#snippet rules()}
  {#if s.rules.length}
    <div class="rules">
      {#each s.rules as r}
        <span class="rule" class:fuzzy={r.status === "fuzzy"} class:broken={r.status === "broken"}>
          <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            {#if r.status === "ok"}<path d="M5 12l5 5 9-10" />{:else if r.status === "fuzzy"}<path d="M4 13 Q8 8 12 12 Q16 16 20 11" />{:else}<path d="M6 6l12 12M18 6L6 18" />{/if}
          </svg>
          <span>{r.text}</span>
          {#if r.status !== "ok"}<span class="st">{r.status}</span>{/if}
        </span>
      {/each}
    </div>
  {/if}
{/snippet}

{#if wide}
  <div class="wide">
    <div class="col face-col">
      {@render moodBlock(96, true)}
      <div class="meta center">
        {#if meta}<span>{meta}</span>{/if}
        {#if s.needs_you && !paused}<button class="small" onclick={() => api.notDrift(s.id)}>Not drift</button>{/if}
      </div>
    </div>
    <div class="col mid">
      <GoalCard {s} />
      {#if s.goal}
        <Tether mood={paused ? "asleep" : s.shown} {why} />
        {@render claudeCard()}
      {/if}
      {@render rules()}
    </div>
    <div class="col steer-col">
      <SteerBox {s} color={m.color} roomy />
    </div>
  </div>
{:else}
  <div class="portrait">
    {@render moodBlock(68, false)}
    <div class="stack">
      <GoalCard {s} />
      {#if s.goal}
        <Tether mood={paused ? "asleep" : s.shown} {why} />
        {@render claudeCard()}
      {/if}
    </div>
    {@render rules()}
    <div class="bottom"><SteerBox {s} color={m.color} /></div>
  </div>
{/if}

<style>
  .portrait { display: flex; flex-direction: column; gap: 10px; padding-bottom: 2px; }
  .bottom { margin-top: 2px; }
  .stack { display: flex; flex-direction: column; }
  .mood { display: flex; align-items: center; gap: 14px; }
  .face-wrap { position: relative; display: inline-flex; }
  .mood.center { flex-direction: column; text-align: center; gap: 10px; }
  .words { display: flex; flex-direction: column; gap: 4px; min-width: 0; flex-grow: 1; }
  .word { font: 700 26px/1 "Bricolage Grotesque", sans-serif; }
  .center .word { font-size: 30px; }
  .summary { font-size: 14px; line-height: 1.35; }
  .meta { display: flex; align-items: center; gap: 8px; font-size: 12px; color: var(--text-3); }
  .meta.center { flex-direction: column; margin-top: auto; }
  .small { height: 24px; padding: 0 8px; border-radius: 7px; border: 1px solid var(--line); background: transparent; color: var(--text-2); font-size: 11px; white-space: nowrap; }
  .card { display: flex; flex-direction: column; gap: 6px; padding: 12px 14px; border-radius: 16px; background: var(--surface); }
  .claude { border: 1.5px solid; }
  .head { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
  .tag { padding: 2px 8px; border-radius: 999px; color: var(--bg); font-size: 11px; font-weight: 600; white-space: nowrap; }
  .take { font-size: 15px; line-height: 1.4; }
  .sub { font-size: 12px; line-height: 1.4; color: var(--text-2); }
  .dim { color: var(--text-3); }
  .rules { display: flex; flex-wrap: wrap; gap: 6px; }
  .rule { display: flex; align-items: center; gap: 6px; padding: 5px 10px; border-radius: 999px; background: var(--surface); border: 1px solid var(--surface); font-size: 12px; stroke: #7CE0B5; }
  .rule.fuzzy { border-color: var(--line); stroke: #FFB547; }
  .rule.broken { border-color: #FF7A7A; stroke: #FF7A7A; }
  .rule svg { stroke: inherit; flex-shrink: 0; }
  .rule .st { color: #FFB547; }
  .rule.broken .st { color: #FF7A7A; }
  .wide { display: grid; grid-template-columns: minmax(150px, 0.8fr) minmax(220px, 2fr) minmax(180px, 1fr); gap: 14px; }
  .col { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .face-col { background: var(--deep); border-radius: 20px; padding: 18px 14px; align-items: center; }
  .mid { min-width: 0; }
  .steer-col :global(.steer) { border-top: 0; padding-top: 0; height: 100%; }
  .steer-col :global(textarea) { flex-grow: 1; }
</style>

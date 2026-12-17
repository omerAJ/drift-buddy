<script lang="ts">
  import { api, clock, MOOD, type Session } from "./api";
  import Bubbles from "./Bubbles.svelte";

  let { s, color, roomy = false }: { s: Session; color: string; roomy?: boolean } = $props();

  let note = $state("");
  let open = $state(false);
  let sending = $state(false);
  let whoosh = $state(0);
  let wantsOpen = $derived(roomy || open || s.needs_you || (s.steer !== null && s.steer.rechecked_at === null));

  async function send() {
    if (!note.trim()) return;
    sending = true;
    try {
      await api.sendSteer(s.id, note);
      note = "";
      whoosh++;
    } finally {
      sending = false;
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) send();
  }

  let st = $derived(s.steer);
  let pending = $derived(!!st && st.delivered_at === null);
  let waitText = $derived(
    s.busy
      ? "Reaches Claude after its next step."
      : s.listening
        ? "Claude's idle, so this wakes it up right away."
        : "Claude's idle, so it goes in with your next message.",
  );
</script>

<div class="steer">
  {#if !wantsOpen}
    <button class="open" onclick={() => (open = true)}>Steer this session</button>
  {:else}
    <label for="steer-{s.id}">Steer this session</label>
    <textarea id="steer-{s.id}" rows="2" placeholder="e.g. Toolbar can wait. Back to the merge bug." bind:value={note} onkeydown={onKey}></textarea>

    {#if st}
      <div class="track" aria-live="polite">
        <span class="step on"><i></i>Sent <em>{clock(st.sent_at)}</em></span>
        <span class="step" class:on={st.delivered_at}><i></i>Delivered
          {#if st.delivered_at}<em>{clock(st.delivered_at)} · {st.delivered_via}</em>{/if}</span>
        <span class="step" class:on={st.rechecked_at}><i></i>{st.rechecked_at ? "Rechecked" : st.delivered_at ? "Rechecking at end of turn…" : "Recheck"}
          {#if st.rechecked_at && st.mood_after}<em>{clock(st.rechecked_at)} · {MOOD[st.mood_after].word.toLowerCase()}</em>{/if}</span>
      </div>
    {/if}

    <div class="row">
      <span class="hint">
        {#if pending}{waitText} <button class="link" onclick={() => api.cancelSteer(s.id)}>Take it back</button>
        {:else}Sent with the goal and what drifted. {waitText}{/if}
      </span>
      <span class="send-wrap">
        <button class="send" style="background:{color}" onclick={send} disabled={sending || !note.trim()}>Send steer</button>
        {#key whoosh}{#if whoosh}<Bubbles count={4} {color} spread={50} rise={46} />{/if}{/key}
      </span>
    </div>
  {/if}
</div>

<style>
  .steer { display: flex; flex-direction: column; gap: 8px; padding-top: 12px; border-top: 1px solid var(--raised); container-type: inline-size; }
  /* A narrow column (the wide layout): button on top at full width, the hint under it. */
  @container (max-width: 300px) {
    .steer .row { flex-direction: column-reverse; align-items: stretch; gap: 8px; }
    .steer .send { width: 100%; }
  }
  label { font-size: 13px; font-weight: 600; }
  textarea {
    box-sizing: border-box; width: 100%; resize: none; border-radius: 12px; border: 1px solid var(--line);
    background: var(--surface); color: var(--text); font: 13px/1.4 Inter, sans-serif; padding: 10px 12px;
  }
  textarea::placeholder { color: var(--text-3); }
  .row { display: flex; align-items: center; gap: 10px; }
  .send-wrap { position: relative; flex-shrink: 0; }
  .send:not(:disabled):active { scale: 0.96; }
  .send { transition: scale 120ms, opacity 200ms; }
  .hint { flex-grow: 1; font-size: 12px; line-height: 1.35; color: var(--text-3); }
  .send { height: 40px; padding: 0 16px; border-radius: 12px; color: var(--bg); font-size: 13px; font-weight: 600; white-space: nowrap; }
  .send:disabled { opacity: 0.55; cursor: default; }
  .open { height: 42px; border-radius: 12px; border: 1px solid var(--line); background: transparent; color: var(--text); font-size: 13px; font-weight: 600; }
  .link { background: none; padding: 0; color: var(--text-2); text-decoration: underline; font-size: 12px; }
  .track { display: flex; flex-direction: column; gap: 4px; padding: 8px 10px; border-radius: 10px; background: var(--deep); font-size: 12px; }
  .step { display: flex; align-items: center; gap: 6px; color: var(--text-3); }
  .step.on { color: var(--text); }
  .step i { width: 8px; height: 8px; border-radius: 4px; border: 1.5px solid currentColor; box-sizing: border-box; }
  .step.on i { background: #7CE0B5; border-color: #7CE0B5; }
  .step em { font-style: normal; color: var(--text-3); }
</style>

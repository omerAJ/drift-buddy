<script lang="ts">
  import { api, type Session } from "./api";

  let { s }: { s: Session } = $props();

  let editing = $state(false);
  let goal = $state("");
  let done = $state("");
  let rules = $state("");

  function startEdit() {
    goal = s.goal?.text ?? "";
    done = s.goal?.done_when ?? "";
    rules = s.rules.map((r) => r.text).join("\n");
    editing = true;
  }

  async function save(tell: boolean) {
    const list = rules.split("\n").map((r) => r.trim()).filter(Boolean);
    await api.editGoal(s.id, goal, done, list, tell);
    editing = false;
  }

  let source = $derived(
    !s.goal ? "Goal · listening" : s.goal.locked ? `Goal · v${s.goal.version} · locked` : "Goal · draft from 1st message",
  );
</script>

{#if s.pivot && !editing}
  <div class="card pivot">
    <div class="label">New goal?</div>
    <div class="text">{s.pivot}</div>
    <div class="row">
      <button class="primary" onclick={() => api.acceptPivot(s.id)}>Use it</button>
      <button class="ghost" onclick={() => api.dismissPivot(s.id)}>Keep the old one</button>
    </div>
  </div>
{/if}

{#if editing}
  <div class="card edit">
    <div class="label">Editing · saves a new version</div>
    <label for="g-goal">Goal: the outcome we're after</label>
    <textarea id="g-goal" rows="2" bind:value={goal}></textarea>
    <label for="g-done">Done when</label>
    <input id="g-done" bind:value={done} />
    <label for="g-rules">Rules, one per line</label>
    <textarea id="g-rules" rows="3" bind:value={rules}></textarea>
    <div class="hint">Side quests are fine. Claude only has to say how each one ties back.</div>
    <div class="row">
      <button class="primary grow" onclick={() => save(true)} disabled={!goal.trim()}>Save &amp; tell Claude</button>
      <button class="ghost" onclick={() => save(false)} disabled={!goal.trim()}>Wording only</button>
      <button class="ghost" onclick={() => (editing = false)} aria-label="Cancel">✕</button>
    </div>
  </div>
{:else}
  <div class="card">
    <div class="head">
      <span class="label grow">{source}</span>
      <button class="chip" onclick={startEdit} aria-label="Edit goal and rules">
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="#F3F1EA" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 20h4L19 9l-4-4L4 16v4z" /></svg>
        {s.goal ? "Edit" : "Write it"}
      </button>
    </div>
    {#if s.goal}
      <div class="text">{s.goal.text}</div>
      {#if s.goal.done_when}<div class="sub">Done when: {s.goal.done_when}</div>{/if}
      {#if !s.goal.locked}
        <div class="row">
          <button class="primary" onclick={() => api.confirmGoal(s.id)}>
            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="#15151C" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12l5 5 9-10" /></svg>
            Looks right
          </button>
          <span class="hint">Locks by itself at the first compact</span>
        </div>
      {/if}
    {:else}
      <div class="sub">{s.turns > 0 ? "Drafting from your first message…" : "Say what you're working on. I'll draft it from your words."}</div>
    {/if}
  </div>
{/if}

<style>
  .card { display: flex; flex-direction: column; gap: 6px; padding: 12px 14px; border-radius: 16px; background: var(--surface); }
  .edit { gap: 9px; border: 1.5px solid var(--text); }
  .pivot { border: 1.5px dashed var(--text-3); margin-bottom: 10px; }
  .head { display: flex; align-items: center; gap: 6px; }
  .grow { flex-grow: 1; }
  .text { font-size: 15px; line-height: 1.4; font-weight: 600; }
  .sub { font-size: 12px; line-height: 1.4; color: var(--text-2); }
  .hint { font-size: 11px; line-height: 1.35; color: var(--text-3); }
  .row { display: flex; align-items: center; gap: 8px; padding-top: 2px; }
  label { font-size: 12px; font-weight: 600; }
  textarea, input {
    box-sizing: border-box; width: 100%; resize: none; border-radius: 10px; border: 1px solid var(--line);
    background: var(--bg); color: var(--text); font: 13px/1.4 Inter, sans-serif; padding: 8px 10px;
  }
  .chip { display: flex; align-items: center; gap: 4px; height: 26px; padding: 0 8px; border-radius: 8px; background: var(--raised); color: var(--text); font-size: 12px; }
  .primary { display: flex; align-items: center; justify-content: center; gap: 5px; height: 30px; padding: 0 10px; border-radius: 8px; background: var(--text); color: var(--bg); font-size: 12px; font-weight: 600; }
  .ghost { height: 30px; padding: 0 10px; border-radius: 8px; border: 1px solid var(--line); background: transparent; color: var(--text); font-size: 12px; }
  .edit .primary, .edit .ghost { height: 38px; font-size: 13px; }
  button:disabled { opacity: 0.5; cursor: default; }
</style>

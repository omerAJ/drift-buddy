<script lang="ts">
  import { tick } from "svelte";
  import { api, type Session } from "./api";

  let { s }: { s: Session } = $props();

  const MAX = 8;
  let editing = $state(false);
  let draft = $state<string[]>([]);
  let inputs = $state<HTMLInputElement[]>([]);
  let saving = $state(false);

  async function focus(i: number) {
    await tick();
    const el = inputs[Math.max(0, Math.min(i, draft.length - 1))];
    el?.focus();
    el?.setSelectionRange(el.value.length, el.value.length);
  }

  /** Open the editor on rule `i` (or a fresh line when `i` is past the end). */
  function startEdit(i: number) {
    draft = s.rules.map((r) => r.text);
    if (i >= draft.length && draft.length < MAX) draft.push("");
    editing = true;
    focus(i);
  }

  function add() {
    if (draft.length >= MAX) return;
    draft.push("");
    focus(draft.length - 1);
  }

  function remove(i: number) {
    draft.splice(i, 1);
    if (draft.length) focus(i - 1);
  }

  function onKey(e: KeyboardEvent, i: number) {
    if (e.key === "Escape") {
      editing = false;
    } else if (e.key === "Enter") {
      e.preventDefault();
      if (e.ctrlKey || e.metaKey) save(true);
      else if (i === draft.length - 1) {
        if (draft[i].trim()) add();
      } else focus(i + 1);
    } else if (e.key === "Backspace" && !draft[i] && draft.length > 1) {
      e.preventDefault();
      remove(i);
    }
  }

  async function save(tell: boolean) {
    saving = true;
    try {
      await api.editRules(s.id, draft.map((r) => r.trim()).filter(Boolean), tell);
      editing = false;
    } finally {
      saving = false;
    }
  }
</script>

{#if editing}
  <div class="card edit">
    <div class="label">Rules · Claude keeps to these</div>
    {#each draft as _, i (i)}
      <div class="line">
        <input
          bind:this={inputs[i]}
          bind:value={draft[i]}
          maxlength="120"
          placeholder={i === 0 ? "e.g. Use Bun, not npm" : "Another rule"}
          aria-label="Rule {i + 1}"
          onkeydown={(e) => onKey(e, i)}
        />
        <button class="x" onclick={() => remove(i)} aria-label="Remove rule {i + 1}" title="Remove">
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
        </button>
      </div>
    {:else}
      <div class="hint">No rules. The goal is all Claude goes by.</div>
    {/each}
    {#if draft.length < MAX}
      <button class="add" onclick={add}>+ Add a rule</button>
    {/if}
    <div class="hint">Kept word for word. Every drift check holds Claude to them.</div>
    <div class="row">
      <button class="primary grow" onclick={() => save(true)} disabled={saving}>Save &amp; tell Claude</button>
      <button class="ghost" onclick={() => save(false)} disabled={saving}>Just save</button>
      <button class="ghost" onclick={() => (editing = false)} aria-label="Cancel">✕</button>
    </div>
  </div>
{:else}
  <div class="rules">
    {#each s.rules as r, i (r.text)}
      <button class="rule" class:fuzzy={r.status === "fuzzy"} class:broken={r.status === "broken"} data-drag onclick={() => startEdit(i)} title="Edit rules">
        <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          {#if r.status === "ok"}<path d="M5 12l5 5 9-10" />{:else if r.status === "fuzzy"}<path d="M4 13 Q8 8 12 12 Q16 16 20 11" />{:else}<path d="M6 6l12 12M18 6L6 18" />{/if}
        </svg>
        <span>{r.text}</span>
        {#if r.status !== "ok"}<span class="st">{r.status}</span>{/if}
      </button>
    {/each}
    <button class="rule more" data-drag onclick={() => startEdit(0)} title={s.rules.length ? "Edit rules" : "Add a rule Claude must keep"}>
      {#if s.rules.length}
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 20h4L19 9l-4-4L4 16v4z" /></svg>
        Edit rules
      {:else}
        + Add a rule
      {/if}
    </button>
  </div>
{/if}

<style>
  .rules { display: flex; flex-wrap: wrap; gap: 6px; }
  .rule {
    display: flex; align-items: center; gap: 6px; padding: 5px 10px; border-radius: 999px; background: var(--surface);
    border: 1px solid var(--surface); color: var(--text); font-size: 12px; text-align: left; stroke: #7ce0b5;
  }
  .rule:hover { border-color: var(--line); }
  .rule.fuzzy { border-color: var(--line); stroke: #ffb547; }
  .rule.broken { border-color: #ff7a7a; stroke: #ff7a7a; }
  .rule svg { stroke: inherit; flex-shrink: 0; }
  .rule .st { color: #ffb547; }
  .rule.broken .st { color: #ff7a7a; }
  .rule.more { background: transparent; border: 1px dashed var(--line); color: var(--text-2); }
  .rule.more:hover { color: var(--text); border-color: var(--text-3); }

  .card { display: flex; flex-direction: column; gap: 8px; padding: 12px 14px; border-radius: 16px; background: var(--surface); }
  .edit { border: 1.5px solid var(--text); }
  .line { display: flex; align-items: center; gap: 6px; }
  input {
    box-sizing: border-box; flex-grow: 1; min-width: 0; border-radius: 10px; border: 1px solid var(--line);
    background: var(--bg); color: var(--text); font: 13px/1.4 Inter, sans-serif; padding: 7px 10px;
  }
  .x {
    display: grid; place-items: center; flex-shrink: 0; width: 28px; height: 28px; border-radius: 8px;
    background: transparent; color: var(--text-3);
  }
  .x:hover { background: var(--raised); color: var(--text); }
  .add {
    align-self: flex-start; height: 28px; padding: 0 10px; border-radius: 8px; border: 1px dashed var(--line);
    background: transparent; color: var(--text-2); font-size: 12px;
  }
  .add:hover { color: var(--text); border-color: var(--text-3); }
  .hint { font-size: 11px; line-height: 1.35; color: var(--text-3); }
  .row { display: flex; align-items: center; gap: 8px; padding-top: 2px; }
  .grow { flex-grow: 1; }
  .primary {
    display: flex; align-items: center; justify-content: center; height: 38px; padding: 0 10px; border-radius: 8px;
    background: var(--text); color: var(--bg); font-size: 13px; font-weight: 600;
  }
  .ghost { height: 38px; padding: 0 10px; border-radius: 8px; border: 1px solid var(--line); background: transparent; color: var(--text); font-size: 13px; }
  button:disabled { opacity: 0.5; cursor: default; }
</style>

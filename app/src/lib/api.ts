import { invoke } from "@tauri-apps/api/core";

export type Mood = "on_goal" | "exploring" | "drifting" | "lost" | "asleep" | "unknown";
export type RuleStatus = "ok" | "fuzzy" | "broken";

export interface Goal { text: string; done_when: string; locked: boolean; version: number }
export interface Rule { text: string; status: RuleStatus }
export interface Recap { doing: string; why: string; at: number; turn: number }
export interface Verdict { mood: Mood; sure: string; doing: string; why: string; note: string; seen: string; at: number }
export interface Steer {
  id: string; note: string; sent_at: number;
  delivered_at: number | null; delivered_via: string | null;
  rechecked_at: number | null; mood_after: Mood | null;
}

export interface Session {
  id: string; name: string; title: string; cwd: string;
  started_at: number; last_event_at: number; ended: boolean; busy: boolean;
  turns: number; compactions: number; recent_prompts: string[];
  goal: Goal | null; rules: Rule[]; pivot: string | null;
  recap: Recap | null; recap_missed: boolean;
  verdict: Verdict | null; mood: Mood; side_quest_turns: number;
  checked_at: number | null; steer: Steer | null; seen_shown: string;
  shown: Mood; needs_you: boolean; checking: boolean; listening: boolean;
}

export interface Anchor { right: boolean; bottom: boolean }

export interface View { sessions: Session[]; paused: boolean; now: number }

export const api = {
  list: () => invoke<View>("list"),
  sendSteer: (id: string, note: string) => invoke("send_steer", { id, note }),
  cancelSteer: (id: string) => invoke("cancel_steer", { id }),
  confirmGoal: (id: string) => invoke("confirm_goal", { id }),
  editGoal: (id: string, text: string, doneWhen: string, tell: boolean) =>
    invoke("edit_goal", { id, text, doneWhen, tell }),
  editRules: (id: string, rules: string[], tell: boolean) => invoke("edit_rules", { id, rules, tell }),
  notDrift: (id: string) => invoke("not_drift", { id }),
  acceptPivot: (id: string) => invoke("accept_pivot", { id }),
  dismissPivot: (id: string) => invoke("dismiss_pivot", { id }),
  forget: (id: string) => invoke("forget", { id }),
  setPaused: (paused: boolean) => invoke("set_paused", { paused }),
  quit: () => invoke("quit"),
  fitWindow: (w: number, h: number, a: Anchor) => invoke<{ w: number; h: number; anchor: Anchor }>("fit_window", { w, h, right: a.right, bottom: a.bottom }),
  anchor: () => invoke<Anchor>("anchor"),
  pointerHeld: () => invoke<boolean | null>("pointer_held"),
  settle: () => invoke<Anchor>("settle"),
  ready: () => invoke("ready"),
  popOut: (id: string) => invoke("pop_out", { id }),
};

export const MOOD: Record<Mood, { color: string; word: string; note: string }> = {
  on_goal: { color: "#7CE0B5", word: "On goal", note: "Heading straight for the goal." },
  exploring: { color: "#8AB4FF", word: "Exploring", note: "On a side quest with a clear why." },
  drifting: { color: "#FFB547", word: "Drifting", note: "Busy with something it can't tie to the goal." },
  lost: { color: "#FF7A7A", word: "Lost the plot", note: "Doing something that works against the goal." },
  asleep: { color: "#8A889C", word: "Asleep", note: "Nothing happening." },
  unknown: { color: "#8A889C", word: "Can't see", note: "Hooks went quiet. Try a new session." },
};

export function ago(ms: number, now: number): string {
  const s = Math.max(0, Math.round((now - ms) / 1000));
  if (s < 45) return "just now";
  const m = Math.round(s / 60);
  if (m < 60) return `${m} min ago`;
  const h = Math.round(m / 60);
  return `${h} h ago`;
}

export function idle(ms: number, now: number): string {
  const m = Math.max(0, Math.round((now - ms) / 60000));
  return m < 60 ? `${m} min` : `${Math.round(m / 60)} h`;
}

export function clock(ms: number): string {
  return new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

/** Display name; adds a short id when two sessions share a folder. */
export function label(s: Session, all: Session[]): string {
  const name = s.name || "session";
  const twins = all.filter((o) => o.name === s.name).length > 1;
  return twins ? `${name}·${s.id.slice(0, 4)}` : name;
}

/** "doing → why", from the last check, or Claude's own recap. */
export function doingWhy(s: Session): { doing: string; why: string } {
  if (s.verdict && s.verdict.doing) return { doing: s.verdict.doing, why: s.verdict.why };
  if (s.recap) return { doing: s.recap.doing, why: s.recap.why };
  return { doing: "", why: "" };
}

export function note(s: Session, now: number): string {
  if (s.shown === "asleep") return `Idle ${idle(s.last_event_at, now)}.`;
  if (s.shown === "unknown") return MOOD.unknown.note;
  if (!s.goal) return s.turns > 0 ? "Drafting the goal from your first message…" : "Say what you're working on. I'll draft the goal.";
  if (s.verdict && s.verdict.mood === s.shown && s.verdict.note) return s.verdict.note;
  return MOOD[s.shown].note;
}

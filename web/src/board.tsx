// The kanban board: columns by status, with epics (group work by *what*),
// rich card detail, assignees, an epic filter and group-by-epic swimlanes.
// Sprints (group by *when*) layer on top in a later phase.
import { useEffect, useMemo, useState, type FormEvent } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import {
  DndContext,
  PointerSensor,
  useDraggable,
  useDroppable,
  useSensor,
  useSensors,
  type DragEndEvent,
} from "@dnd-kit/core";
import { api } from "./api/client";
import type { components } from "./api/schema";
import { Icon } from "./icons";
import { useToast } from "./toast";
import { PageEditor } from "./editor";
import { msg, initialsOf } from "./util";
import { t, tn } from "./i18n";

type Card = components["schemas"]["Card"];
type Epic = components["schemas"]["Epic"];
type Sprint = components["schemas"]["Sprint"];
type Programme = components["schemas"]["Programme"];
type Member = components["schemas"]["Member"];
type Label = components["schemas"]["Label"];
type ChecklistItem = components["schemas"]["ChecklistItem"];
type Burndown = components["schemas"]["Burndown"];

// Labels are English keys, translated at the render site via t(…) so they
// follow a locale change (module-level t() would freeze the import-time value).
const COLUMNS: { key: string; label: string }[] = [
  { key: "todo", label: "To do" },
  { key: "doing", label: "Doing" },
  { key: "done", label: "Done" },
];

// Epic colour tokens → palette. `solid` is the dot/stripe, `soft` the chip
// background, `ink` the chip text.
type Swatch = { solid: string; soft: string; ink: string };
export const EPIC_COLORS: Record<string, Swatch> = {
  emerald: { solid: "#1f9d6b", soft: "#e4f3ec", ink: "#146449" },
  teal: { solid: "#0d9aa3", soft: "#e0f2f3", ink: "#0a5f66" },
  sky: { solid: "#2b86d6", soft: "#e4f0fb", ink: "#1b568c" },
  indigo: { solid: "#5b63d6", soft: "#e9eafb", ink: "#3b41a0" },
  violet: { solid: "#8b5cd6", soft: "#f0e9fb", ink: "#5f3ba0" },
  rose: { solid: "#d6456f", soft: "#fbe7ee", ink: "#9c2d4e" },
  amber: { solid: "#cf8a1a", soft: "#f8efdc", ink: "#8a5c0f" },
  slate: { solid: "#64748b", soft: "#eef1f4", ink: "#3f4a57" },
};
const COLOR_KEYS = Object.keys(EPIC_COLORS);
export function swatch(color?: string | null): Swatch {
  return EPIC_COLORS[color ?? "slate"] ?? EPIC_COLORS.slate;
}

// Card priority 0..4. index 0 (none) shows no indicator.
const PRIO: ({ label: string; color: string } | null)[] = [
  null,
  { label: "Low", color: "#64748b" },
  { label: "Medium", color: "#2b86d6" },
  { label: "High", color: "#cf8a1a" },
  { label: "Urgent", color: "#d6456f" },
];
const prioCmp = (a: Card, b: Card) =>
  (b.priority ?? 0) - (a.priority ?? 0) || a.position - b.position;

const EPIC_STATUS: { key: string; label: string }[] = [
  { key: "planned", label: "Planned" },
  { key: "active", label: "Active" },
  { key: "done", label: "Done" },
];

const SPRINT_STATUS: { key: string; label: string }[] = [
  { key: "upcoming", label: "Upcoming" },
  { key: "active", label: "Active" },
  { key: "completed", label: "Completed" },
];

export function fmtRange(a?: string | null, b?: string | null): string {
  const d = (s?: string | null) =>
    s ? new Date(s + "T00:00:00").toLocaleDateString(undefined, { month: "short", day: "numeric" }) : "";
  if (a && b) return `${d(a)} – ${d(b)}`;
  if (a) return t("from {date}", { date: d(a) });
  if (b) return t("until {date}", { date: d(b) });
  return t("no dates");
}

function daysLeft(ends?: string | null): number | null {
  if (!ends) return null;
  const end = new Date(ends + "T23:59:59").getTime();
  return Math.ceil((end - Date.now()) / 86400000);
}

function dueMeta(due?: string | null, done?: boolean) {
  if (!due) return null;
  const label = new Date(due + "T00:00:00").toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
  });
  if (done) return { label, cls: "done" };
  const dl = daysLeft(due);
  const cls = dl === null ? "" : dl < 0 ? "over" : dl <= 2 ? "soon" : "";
  return { label, cls };
}

// A card count split by workflow status, so a progress bar can show the shape
// of the work (done / in progress / to do), not just a single percentage.
type Seg = { done: number; doing: number; todo: number; total: number };

function segOf(cards: Card[]): Seg {
  const s: Seg = { done: 0, doing: 0, todo: 0, total: cards.length };
  for (const c of cards) {
    if (c.status === "done") s.done++;
    else if (c.status === "doing") s.doing++;
    else s.todo++;
  }
  return s;
}

function SegBar({ seg, big }: { seg: Seg; big?: boolean }) {
  const pct = (n: number) => (seg.total ? (n / seg.total) * 100 : 0);
  return (
    <span
      className={"progress-bar seg" + (big ? " big" : "")}
      title={t("{done} done · {doing} in progress · {todo} to do", { done: seg.done, doing: seg.doing, todo: seg.todo })}
    >
      <span className="seg-done" style={{ width: `${pct(seg.done)}%` }} />
      <span className="seg-doing" style={{ width: `${pct(seg.doing)}%` }} />
    </span>
  );
}

// The "current" sprint is derived from dates (today within its range), not the
// manual status — so the two can't drift. A manually "active" sprint is a
// fallback when none is date-current.
function isCurrentSprint(s: Sprint): boolean {
  if (s.status === "completed") return false;
  if (!s.starts_on && !s.ends_on) return false;
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  const t = today.getTime();
  const start = s.starts_on ? new Date(s.starts_on + "T00:00:00").getTime() : -Infinity;
  const end = s.ends_on ? new Date(s.ends_on + "T23:59:59").getTime() : Infinity;
  return t >= start && t <= end;
}

function currentSprint(sprints: Sprint[]): Sprint | undefined {
  const byDate = sprints
    .filter(isCurrentSprint)
    .sort((a, b) => (a.ends_on ?? "").localeCompare(b.ends_on ?? ""));
  return byDate[0] ?? sprints.find((s) => s.status === "active");
}

function SprintHeader({
  sprint,
  seg,
  pts,
  velocity,
  onComplete,
}: {
  sprint: Sprint;
  seg: Seg;
  pts?: { committed: number; done: number } | null;
  velocity?: number | null;
  onComplete?: () => void;
}) {
  const dl = daysLeft(sprint.ends_on);
  const p = seg.total === 0 ? 0 : Math.round((seg.done / seg.total) * 100);
  const completed = sprint.status === "completed";
  const overCapacity = velocity != null && pts != null && pts.committed > velocity;
  return (
    <div className="sprint-header">
      <div className="sh-row">
        <span className={"as-badge" + (completed ? " muted" : "")}>
          <Icon name="calendar" size={13} /> {completed ? t("Completed") : t("Sprint")}
        </span>
        <span className="sh-name">{sprint.name}</span>
        <span className="sprint-dates">{fmtRange(sprint.starts_on, sprint.ends_on)}</span>
        {!completed && dl !== null && (
          <span className={"sh-days" + (dl < 0 ? " over" : dl <= 2 ? " soon" : "")}>
            {dl < 0
              ? t("ended {n}d ago", { n: -dl })
              : dl === 0
                ? t("ends today")
                : tn("{n} day left", "{n} days left", dl)}
          </span>
        )}
        <span className="sh-prog">
          {seg.done}/{seg.total} {t("done")} · {p}%
          {pts && (
            <>
              {" · "}
              <span title={t("Story points done / committed")}>
                {pts.done}/{pts.committed} {t("pts")}
              </span>
            </>
          )}
        </span>
        {velocity != null && (
          <span
            className={"sh-days" + (overCapacity ? " soon" : "")}
            title={t("Average points delivered in completed sprints")}
          >
            {t("velocity ~{n} pts", { n: velocity })}
          </span>
        )}
        {onComplete && !completed && (
          <button className="ghost sh-complete" onClick={onComplete}>
            <Icon name="check" size={14} /> {t("Complete sprint")}
          </button>
        )}
      </div>
      {sprint.goal && <div className="sh-goal">{sprint.goal}</div>}
      <SegBar seg={seg} big />
    </div>
  );
}

function BurndownChart({ data }: { data: Burndown }) {
  const pts = data.points;
  const fmtDay = (s?: string | null) =>
    s
      ? new Date(s + "T00:00:00").toLocaleDateString(undefined, {
          month: "short",
          day: "numeric",
        })
      : "";

  if (pts.length === 0) {
    return (
      <div className="burndown-card card">
        <div className="bd-head">
          <Icon name="layout" size={14} /> {t("Burndown")}
        </div>
        <div className="faint" style={{ fontSize: 13 }}>
          {t("No activity yet — the chart fills in as cards move during the sprint.")}
        </div>
      </div>
    );
  }

  const usePts = pts[pts.length - 1].committed > 0;
  const rem = (p: Burndown["points"][number]) => (usePts ? p.remaining : p.remaining_cards);
  const cap = (p: Burndown["points"][number]) => (usePts ? p.committed : p.committed_cards);
  const scope = Math.max(1, ...pts.map(cap));

  const W = 640;
  const H = 180;
  const padL = 8;
  const padR = 10;
  const padT = 12;
  const padB = 10;
  const t0 = data.starts_on
    ? Date.parse(data.starts_on + "T00:00:00")
    : Date.parse(pts[0].at);
  let t1 = data.ends_on
    ? Date.parse(data.ends_on + "T23:59:59")
    : Date.parse(pts[pts.length - 1].at);
  if (t1 <= t0) t1 = t0 + 86_400_000;
  const now = Date.now();
  const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));
  const X = (t: number) => padL + ((clamp(t, t0, t1) - t0) / (t1 - t0)) * (W - padL - padR);
  const Y = (v: number) => padT + (1 - v / scope) * (H - padT - padB);

  // Actual line as a step (work drops at discrete event times), extended flat to
  // "now" (or the sprint end).
  let d = `M ${X(Date.parse(pts[0].at))} ${Y(rem(pts[0]))}`;
  for (let i = 1; i < pts.length; i++) {
    d += ` H ${X(Date.parse(pts[i].at))} V ${Y(rem(pts[i]))}`;
  }
  d += ` H ${X(Math.min(now, t1))}`;
  const ideal = `M ${X(t0)} ${Y(scope)} L ${X(t1)} ${Y(0)}`;
  const showNow = now >= t0 && now <= t1;

  return (
    <div className="burndown-card card">
      <div className="bd-head">
        <Icon name="layout" size={14} /> {t("Burndown")}{" "}
        <span className="faint">
          · {usePts ? t("points") : t("cards")} · {t("scope")} {scope}
        </span>
      </div>
      <svg viewBox={`0 0 ${W} ${H}`} className="bd-svg" preserveAspectRatio="none">
        <line x1={padL} y1={Y(0)} x2={W - padR} y2={Y(0)} className="bd-axis" />
        {showNow && (
          <line x1={X(now)} y1={padT} x2={X(now)} y2={Y(0)} className="bd-now" />
        )}
        <path d={ideal} className="bd-ideal" />
        <path d={d} className="bd-actual" />
      </svg>
      <div className="bd-x">
        <span>{fmtDay(data.starts_on) || t("start")}</span>
        <span>{fmtDay(data.ends_on) || t("end")}</span>
      </div>
    </div>
  );
}

type Carry = "next" | "backlog" | "keep";
type CompleteAction =
  | { kind: "carry"; carry: Carry; nextId?: string }
  | { kind: "new"; name: string; starts_on: string | null; ends_on: string | null };

// Draft the following sprint: increment a trailing number in the name, and date
// it to follow on with the same length.
function nextSprintDraft(s: Sprint): {
  name: string;
  starts_on: string | null;
  ends_on: string | null;
} {
  const m = s.name.match(/^(.*?)(\d+)\s*$/);
  const name = m ? `${m[1]}${Number(m[2]) + 1}` : `${s.name} (next)`;
  let starts_on: string | null = null;
  let ends_on: string | null = null;
  if (s.starts_on && s.ends_on) {
    // Parse/format in UTC so the date string doesn't drift by a day.
    const start0 = Date.parse(s.starts_on + "T00:00:00Z");
    const end0 = Date.parse(s.ends_on + "T00:00:00Z");
    const lenDays = Math.round((end0 - start0) / 86_400_000);
    const iso = (ms: number) => new Date(ms).toISOString().slice(0, 10);
    starts_on = iso(end0 + 86_400_000);
    ends_on = iso(end0 + 86_400_000 + lenDays * 86_400_000);
  }
  return { name, starts_on, ends_on };
}

function CompleteSprintModal({
  sprint,
  seg,
  sprints,
  onComplete,
  onClose,
}: {
  sprint: Sprint;
  seg: Seg;
  sprints: Sprint[];
  onComplete: (action: CompleteAction) => void;
  onClose: () => void;
}) {
  const incomplete = seg.total - seg.done;
  const others = sprints
    .filter((s) => s.id !== sprint.id && s.status !== "completed")
    .sort((a, b) => (a.starts_on ?? "").localeCompare(b.starts_on ?? ""));
  const draft = nextSprintDraft(sprint);
  const [startNext, setStartNext] = useState(true);
  const [nextName, setNextName] = useState(draft.name);
  const [carry, setCarry] = useState<Carry>(others.length ? "next" : "backlog");
  const [nextId, setNextId] = useState(others[0]?.id ?? "");

  const submit = () => {
    if (startNext && nextName.trim()) {
      onComplete({
        kind: "new",
        name: nextName.trim(),
        starts_on: draft.starts_on,
        ends_on: draft.ends_on,
      });
    } else {
      onComplete({ kind: "carry", carry, nextId: carry === "next" ? nextId : undefined });
    }
  };

  return (
    <div className="drawer-scrim" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3>{t("Complete {name}", { name: sprint.name })}</h3>
          <button className="btn-icon" onClick={onClose} title={t("Close")}>
            <Icon name="close" size={18} />
          </button>
        </div>
        <p className="modal-sub">
          <b>{seg.done}</b> {t("done")} · <b>{incomplete}</b> {t("still open.")}
        </p>

        <label className={"carry-opt start-next" + (startNext ? " on" : "")}>
          <input type="checkbox" checked={startNext} onChange={(e) => setStartNext(e.target.checked)} />
          <span className="carry-main sn-main">
            <span>{t("Start the next sprint")}</span>
            {startNext && (
              <input
                className="sn-name"
                value={nextName}
                onClick={(e) => e.stopPropagation()}
                onChange={(e) => setNextName(e.target.value)}
              />
            )}
            <span className="faint sn-dates">
              {draft.starts_on ? fmtRange(draft.starts_on, draft.ends_on) : t("no dates")}
            </span>
          </span>
        </label>

        {startNext ? (
          incomplete > 0 && (
            <p className="modal-sub sn-note">
              {tn("The {n} open card will carry into", "The {n} open cards will carry into", incomplete)}{" "}
              <b>{nextName || t("the next sprint")}</b>.
            </p>
          )
        ) : (
          incomplete > 0 && (
            <div className="carry-opts">
              <label className={"carry-opt" + (carry === "next" ? " on" : "") + (others.length ? "" : " disabled")}>
                <input
                  type="radio"
                  name="carry"
                  checked={carry === "next"}
                  disabled={!others.length}
                  onChange={() => setCarry("next")}
                />
                <span className="carry-main">
                  {t("Move to next sprint")}
                  {others.length ? (
                    <select
                      value={nextId}
                      onClick={(e) => e.stopPropagation()}
                      onChange={(e) => {
                        setNextId(e.target.value);
                        setCarry("next");
                      }}
                    >
                      {others.map((s) => (
                        <option key={s.id} value={s.id}>
                          {s.name}
                        </option>
                      ))}
                    </select>
                  ) : (
                    <span className="faint"> {t("— no other sprint yet")}</span>
                  )}
                </span>
              </label>
              <label className={"carry-opt" + (carry === "backlog" ? " on" : "")}>
                <input
                  type="radio"
                  name="carry"
                  checked={carry === "backlog"}
                  onChange={() => setCarry("backlog")}
                />
                <span className="carry-main">{t("Move to the backlog")}</span>
              </label>
              <label className={"carry-opt" + (carry === "keep" ? " on" : "")}>
                <input
                  type="radio"
                  name="carry"
                  checked={carry === "keep"}
                  onChange={() => setCarry("keep")}
                />
                <span className="carry-main">{t("Keep them in this sprint")}</span>
              </label>
            </div>
          )
        )}

        <div className="modal-foot">
          <button className="ghost" onClick={onClose}>
            {t("Cancel")}
          </button>
          <button onClick={submit} disabled={startNext && !nextName.trim()}>
            <Icon name="check" size={15} /> {t("Complete sprint")}
          </button>
        </div>
      </div>
    </div>
  );
}

function BacklogColumn({
  count,
  onAdd,
  children,
}: {
  count: number;
  onAdd?: (title: string) => void;
  children: React.ReactNode;
}) {
  const { setNodeRef, isOver } = useDroppable({ id: "backlog" });
  return (
    <div ref={setNodeRef} className={"column backlog-col" + (isOver ? " over" : "")}>
      <div className="column-head">
        <h3>{t("Backlog")}</h3>
        <span className="col-count">{count}</span>
      </div>
      <div className="backlog-hint">{t("Drag cards in to plan the sprint")}</div>
      {children}
      {onAdd && <QuickAdd onAdd={onAdd} />}
    </div>
  );
}

// ---------------------------------------------------------------------------

function Avatar({ name }: { name: string }) {
  return (
    <span className="ava" title={name}>
      {initialsOf(name)}
    </span>
  );
}

function EpicChip({ epic, small }: { epic: Epic; small?: boolean }) {
  const s = swatch(epic.color);
  return (
    <span
      className={"epic-chip" + (small ? " sm" : "")}
      style={{ background: s.soft, color: s.ink }}
    >
      <span className="epic-dot" style={{ background: s.solid }} />
      {epic.title}
    </span>
  );
}

// ---------------------------------------------------------------------------

export function Board({
  spaceId,
  initialEpic,
  initialSprint,
}: {
  spaceId: string;
  initialEpic?: string;
  initialSprint?: string;
}) {
  const toast = useToast();
  const [cards, setCards] = useState<Card[]>([]);
  const [epics, setEpics] = useState<Epic[]>([]);
  const [sprints, setSprints] = useState<Sprint[]>([]);
  const [members, setMembers] = useState<Member[]>([]);
  const [err, setErr] = useState<string | null>(null);

  const [filterEpic, setFilterEpic] = useState<string>(initialEpic ?? "all"); // all | none | <epicId>
  const [sprintFilter, setSprintFilter] = useState<string>(initialSprint ?? "all"); // all | backlog | <sprintId>
  const [sprintPicked, setSprintPicked] = useState(!!initialSprint);
  const [grouped, setGrouped] = useState(false);
  const [openCard, setOpenCard] = useState<string | null>(null);
  const [completeOpen, setCompleteOpen] = useState(false);
  const [burndown, setBurndown] = useState<Burndown | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());

  const toggleSelect = (id: string) =>
    setSelected((s) => {
      const n = new Set(s);
      if (n.has(id)) n.delete(id);
      else n.add(id);
      return n;
    });

  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 5 } }),
  );

  async function load() {
    const [c, e, s] = await Promise.all([
      api.GET("/v1/spaces/{space_id}/cards", { params: { path: { space_id: spaceId } } }),
      api.GET("/v1/spaces/{space_id}/epics", { params: { path: { space_id: spaceId } } }),
      api.GET("/v1/spaces/{space_id}/sprints", { params: { path: { space_id: spaceId } } }),
    ]);
    if (c.data) setCards(c.data);
    else setErr(msg(c.error));
    if (e.data) setEpics(e.data);
    if (s.data) setSprints(s.data);
  }
  useEffect(() => {
    load();
    api.GET("/v1/members").then(({ data }) => data && setMembers(data));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [spaceId]);

  // Default the sprint view to the active sprint (once), if there is one.
  const activeSprint = useMemo(() => currentSprint(sprints), [sprints]);
  useEffect(() => {
    if (!sprintPicked && activeSprint) setSprintFilter(activeSprint.id);
  }, [activeSprint, sprintPicked]);
  const pickSprint = (v: string) => {
    setSprintPicked(true);
    setSprintFilter(v);
  };

  const epicById = useMemo(() => {
    const m = new Map<string, Epic>();
    for (const e of epics) m.set(e.id, e);
    return m;
  }, [epics]);
  const memberName = (id?: string | null) =>
    members.find((m) => m.user_id === id)?.display_name ?? null;

  // Context from the current filters, so a quick-add inherits where you are.
  const ctxEpic =
    filterEpic !== "all" && filterEpic !== "none" ? filterEpic : undefined;
  const ctxSprint =
    sprintFilter !== "all" && sprintFilter !== "backlog" ? sprintFilter : undefined;

  async function createCard(body: {
    title: string;
    status?: string;
    epic_id?: string | null;
    sprint_id?: string | null;
  }) {
    const { error } = await api.POST("/v1/spaces/{space_id}/cards", {
      params: { path: { space_id: spaceId } },
      body,
    });
    if (error) setErr(msg(error));
    else load();
  }

  // Persist the full card (the API's UpdateCard replaces all fields).
  async function patchCard(card: Card, patch: Partial<Card>) {
    const next = { ...card, ...patch };
    setCards((cs) => cs.map((c) => (c.id === card.id ? next : c)));
    const { error } = await api.PUT("/v1/cards/{card_id}", {
      params: { path: { card_id: card.id } },
      body: {
        title: next.title,
        status: next.status,
        position: next.position,
        description: next.description,
        epic_id: next.epic_id ?? null,
        sprint_id: next.sprint_id ?? null,
        assignee_id: next.assignee_id ?? null,
        due_date: next.due_date ?? null,
        estimate: next.estimate ?? null,
        priority: next.priority ?? 0,
        labels: next.labels ?? [],
        checklist: next.checklist ?? [],
      },
    });
    if (error) {
      setErr(msg(error));
      load();
    }
  }

  async function delCard(id: string) {
    await api.DELETE("/v1/cards/{card_id}", { params: { path: { card_id: id } } });
    setOpenCard((o) => (o === id ? null : o));
    load();
    toast(t("Card deleted"));
  }

  // Bulk-assign the selected cards to a sprint (or the backlog, target = null).
  async function bulkMove(target: string | null) {
    const ids = [...selected];
    for (const id of ids) {
      const card = cards.find((c) => c.id === id);
      if (card && card.sprint_id !== target) {
        await patchCard(card, { sprint_id: target });
      }
    }
    setSelected(new Set());
    load();
    const where = target ? sprints.find((s) => s.id === target)?.name ?? t("sprint") : t("backlog");
    toast(tn("{n} card → {where}", "{n} cards → {where}", ids.length, { where }));
  }

  async function completeSprint(action: CompleteAction) {
    if (!selectedSprint) return;
    // "new": create the following sprint first, then carry open cards into it.
    let createdId: string | undefined;
    if (action.kind === "new") {
      const { data, error } = await api.POST("/v1/spaces/{space_id}/sprints", {
        params: { path: { space_id: spaceId } },
        body: { name: action.name, starts_on: action.starts_on, ends_on: action.ends_on },
      });
      if (error || !data) {
        toast(msg(error), "error");
        return;
      }
      createdId = data.id;
    }
    const carry: Carry = action.kind === "new" ? "next" : action.carry;
    const nextId = action.kind === "new" ? createdId : action.nextId;
    const { error } = await api.POST("/v1/sprints/{sprint_id}/complete", {
      params: { path: { sprint_id: selectedSprint.id } },
      body: { carry, next_sprint_id: nextId ?? null },
    });
    setCompleteOpen(false);
    if (error) {
      toast(msg(error), "error");
      return;
    }
    toast(
      action.kind === "new" ? t("Sprint completed · next sprint started") : t("Sprint completed"),
    );
    // Follow the work: into the new/next sprint, else the backlog.
    pickSprint(carry === "next" && nextId ? nextId : "backlog");
    load();
  }

  function moveCard(
    cardId: string,
    toStatus: string,
    toEpicKey?: string,
    toSprint?: string | null,
  ) {
    const card = cards.find((c) => c.id === cardId);
    if (!card) return;
    const epic_id =
      toEpicKey === undefined
        ? card.epic_id
        : toEpicKey === "none"
          ? null
          : toEpicKey;
    const sprint_id = toSprint === undefined ? card.sprint_id : toSprint;
    if (
      card.status === toStatus &&
      epic_id === card.epic_id &&
      sprint_id === card.sprint_id
    )
      return;
    const maxPos = Math.max(
      0,
      ...cards.filter((c) => c.status === toStatus).map((c) => c.position),
    );
    void patchCard(card, { status: toStatus, epic_id, sprint_id, position: maxPos + 1 });
  }

  function onDragEnd(ev: DragEndEvent) {
    const cardId = String(ev.active.id);
    const over = ev.over ? String(ev.over.id) : undefined;
    if (!over) return;
    const card = cards.find((c) => c.id === cardId);
    if (over === "backlog") {
      // Pull a card out of the sprint, keeping its status.
      if (card) moveCard(cardId, card.status, undefined, null);
    } else if (over.startsWith("sp::")) {
      // Drop into the active sprint at the chosen column.
      moveCard(cardId, over.slice(4), undefined, sprintFilter);
    } else if (over.includes("::")) {
      const [epicKey, status] = over.split("::");
      moveCard(cardId, status, epicKey);
    } else {
      moveCard(cardId, over);
    }
  }

  const bySprint = useMemo(() => {
    if (sprintFilter === "all") return cards;
    if (sprintFilter === "backlog") return cards.filter((c) => !c.sprint_id);
    return cards.filter((c) => c.sprint_id === sprintFilter);
  }, [cards, sprintFilter]);

  const visible = useMemo(() => {
    if (filterEpic === "all") return bySprint;
    if (filterEpic === "none") return bySprint.filter((c) => !c.epic_id);
    return bySprint.filter((c) => c.epic_id === filterEpic);
  }, [bySprint, filterEpic]);

  const sprintSeg = useMemo(() => {
    if (sprintFilter === "all" || sprintFilter === "backlog") return null;
    return segOf(bySprint);
  }, [bySprint, sprintFilter]);

  const selectedSprint =
    sprintFilter !== "all" && sprintFilter !== "backlog"
      ? sprints.find((s) => s.id === sprintFilter)
      : undefined;
  // Sprint-planning layout: a specific sprint is selected and we're not in
  // epic-swimlane mode. Shows a backlog you can drag cards into/out of.
  const sprintView = !!selectedSprint && !grouped;
  const backlogCards = useMemo(
    () => cards.filter((c) => !c.sprint_id).sort(prioCmp),
    [cards],
  );

  // Points (estimates): committed vs done for the open sprint, and a velocity
  // figure averaged over completed sprints' delivered points.
  const sumPts = (cs: Card[]) => cs.reduce((n, c) => n + (c.estimate ?? 0), 0);
  const sprintPts = useMemo(() => {
    if (!selectedSprint) return null;
    const committed = sumPts(bySprint);
    if (committed === 0) return null; // no estimates — don't show a points line
    return { committed, done: sumPts(bySprint.filter((c) => c.status === "done")) };
  }, [bySprint, selectedSprint]);
  const velocity = useMemo(() => {
    const vals = sprints
      .filter((s) => s.status === "completed")
      .map((s) => sumPts(cards.filter((c) => c.sprint_id === s.id && c.status === "done")))
      .filter((v) => v > 0);
    if (!vals.length) return null;
    return Math.round(vals.reduce((a, b) => a + b, 0) / vals.length);
  }, [sprints, cards]);

  // Burndown is driven by the card-event log; refetch when the sprint or its
  // cards change (a card move writes an event).
  const selSprintId = selectedSprint?.id;
  useEffect(() => {
    if (!selSprintId) {
      setBurndown(null);
      return;
    }
    api
      .GET("/v1/sprints/{sprint_id}/burndown", {
        params: { path: { sprint_id: selSprintId } },
      })
      .then(({ data }) => setBurndown(data ?? null));
  }, [selSprintId, cards]);

  const cardView = (c: Card) => (
    <CardChip
      key={c.id}
      card={c}
      epic={c.epic_id ? epicById.get(c.epic_id) : undefined}
      assignee={memberName(c.assignee_id)}
      hideEpic={grouped || filterEpic === c.epic_id}
      selected={selected.has(c.id)}
      onToggleSelect={() => toggleSelect(c.id)}
      onOpen={() => setOpenCard(c.id)}
    />
  );

  // Swimlane groups: each epic that has visible cards, plus "No epic".
  const lanes = useMemo(() => {
    const out: { key: string; label: string; epic?: Epic }[] = [];
    for (const e of epics) {
      if (cards.some((c) => c.epic_id === e.id))
        out.push({ key: e.id, label: e.title, epic: e });
    }
    if (cards.some((c) => !c.epic_id)) out.push({ key: "none", label: "No epic" });
    return out;
  }, [epics, cards]);

  const open = openCard ? cards.find((c) => c.id === openCard) : undefined;

  return (
    <div className="board-wrap">
      <div className="board-toolbar">
        <div className="board-tools">
          <label className="field-inline">
            <Icon name="calendar" size={14} />
            <select value={sprintFilter} onChange={(e) => pickSprint(e.target.value)}>
              <option value="all">{t("All work")}</option>
              <option value="backlog">{t("Backlog")}</option>
              {sprints.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.name}
                  {s.status === "active" ? t(" (active)") : ""}
                </option>
              ))}
            </select>
          </label>
          {sprintSeg && (
            <span className="sprint-progress" title={t("Cards done in this sprint")}>
              {sprintSeg.done}/{sprintSeg.total} {t("done")}
            </span>
          )}
          <label className="field-inline">
            <Icon name="layout" size={14} />
            <select value={filterEpic} onChange={(e) => setFilterEpic(e.target.value)}>
              <option value="all">{t("All epics")}</option>
              {epics.map((e) => (
                <option key={e.id} value={e.id}>
                  {e.title}
                </option>
              ))}
              <option value="none">{t("No epic")}</option>
            </select>
          </label>
          <button
            type="button"
            className={"ghost toggle" + (grouped ? " on" : "")}
            onClick={() => setGrouped((g) => !g)}
            title={t("Group cards into swimlanes by epic")}
          >
            <Icon name="grid" size={14} /> {t("Swimlanes")}
          </button>
        </div>
      </div>

      {selectedSprint && (
        <SprintHeader
          sprint={selectedSprint}
          seg={sprintSeg ?? { done: 0, doing: 0, todo: 0, total: 0 }}
          pts={sprintPts}
          velocity={velocity}
          onComplete={() => setCompleteOpen(true)}
        />
      )}

      {completeOpen && selectedSprint && (
        <CompleteSprintModal
          sprint={selectedSprint}
          seg={sprintSeg ?? { done: 0, doing: 0, todo: 0, total: 0 }}
          sprints={sprints}
          onComplete={completeSprint}
          onClose={() => setCompleteOpen(false)}
        />
      )}

      {sprintView && burndown && <BurndownChart data={burndown} />}

      <DndContext sensors={sensors} onDragEnd={onDragEnd}>
        {grouped && filterEpic === "all" ? (
          <div className="swimlanes">
            {lanes.map((lane) => (
              <div className="swimlane" key={lane.key}>
                <div className="swimlane-head">
                  {lane.epic ? (
                    <EpicChip epic={lane.epic} />
                  ) : (
                    <span className="epic-chip sm muted-chip">{t("No epic")}</span>
                  )}
                  <span className="col-count">
                    {cards.filter((c) => (lane.key === "none" ? !c.epic_id : c.epic_id === lane.key)).length}
                  </span>
                </div>
                <div className="board">
                  {COLUMNS.map((col) => {
                    const items = cards
                      .filter(
                        (c) =>
                          c.status === col.key &&
                          (lane.key === "none" ? !c.epic_id : c.epic_id === lane.key),
                      )
                      .sort(prioCmp);
                    return (
                      <Column
                        key={col.key}
                        id={`${lane.key}::${col.key}`}
                        label={t(col.label)}
                        count={items.length}
                        compact
                        onAdd={(t) =>
                          createCard({
                            title: t,
                            status: col.key,
                            epic_id: lane.key === "none" ? null : lane.key,
                            sprint_id: ctxSprint,
                          })
                        }
                      >
                        {items.map(cardView)}
                      </Column>
                    );
                  })}
                </div>
              </div>
            ))}
            {lanes.length === 0 && <div className="empty-lanes">{t("No cards yet.")}</div>}
          </div>
        ) : sprintView ? (
          <div className="sprint-plan">
            <BacklogColumn
              count={backlogCards.length}
              onAdd={(t) => createCard({ title: t, epic_id: ctxEpic, sprint_id: null })}
            >
              {backlogCards.map(cardView)}
              {backlogCards.length === 0 && (
                <div className="drop-hint">{t("Backlog is empty")}</div>
              )}
            </BacklogColumn>
            <div className="board sprint-board">
              {COLUMNS.map((col) => {
                const items = visible.filter((c) => c.status === col.key).sort(prioCmp);
                return (
                  <Column
                    key={col.key}
                    id={`sp::${col.key}`}
                    label={t(col.label)}
                    count={items.length}
                    onAdd={(t) =>
                      createCard({
                        title: t,
                        status: col.key,
                        sprint_id: ctxSprint,
                        epic_id: ctxEpic,
                      })
                    }
                  >
                    {items.map(cardView)}
                    {items.length === 0 && (
                      <div className="drop-hint">{t("Drop cards here")}</div>
                    )}
                  </Column>
                );
              })}
            </div>
          </div>
        ) : (
          <div className="board">
            {COLUMNS.map((col) => {
              const items = visible.filter((c) => c.status === col.key);
              return (
                <Column
                  key={col.key}
                  id={col.key}
                  label={t(col.label)}
                  count={items.length}
                  onAdd={(t) =>
                    createCard({
                      title: t,
                      status: col.key,
                      epic_id: ctxEpic,
                      sprint_id: ctxSprint,
                    })
                  }
                >
                  {items.map(cardView)}
                  {items.length === 0 && (
                    <div className="drop-hint">{t("Drop cards here")}</div>
                  )}
                </Column>
              );
            })}
          </div>
        )}
      </DndContext>
      {err && <div className="err">{err}</div>}

      {open && (
        <CardDrawer
          card={open}
          epics={epics}
          sprints={sprints}
          members={members}
          onPatch={(patch) => patchCard(open, patch)}
          onDelete={() => delCard(open.id)}
          onClose={() => setOpenCard(null)}
        />
      )}

      {selected.size > 0 && (
        <div className="bulk-bar">
          <span className="bulk-count">{t("{n} selected", { n: selected.size })}</span>
          <span className="bulk-sep" />
          <label className="bulk-move">
            {t("Move to")}
            <select
              value=""
              onChange={(e) => {
                const v = e.target.value;
                if (v) void bulkMove(v === "backlog" ? null : v);
              }}
            >
              <option value="">{t("choose…")}</option>
              <option value="backlog">{t("Backlog")}</option>
              {sprints
                .filter((s) => s.status !== "completed")
                .map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.name}
                  </option>
                ))}
            </select>
          </label>
          <button className="ghost" onClick={() => setSelected(new Set())}>
            {t("Clear")}
          </button>
        </div>
      )}
    </div>
  );
}

// ---------------------------------------------------------------------------

// The space's structured landing: shows the hierarchy (active sprint, epics
// with their programme + card progress, sprints) and sets work up in context.
// The board itself is one click away via onOpenBoard.
export function SpaceOverview({
  spaceId,
  onOpenBoard,
}: {
  spaceId: string;
  onOpenBoard: (f: { epic?: string; sprint?: string }) => void;
}) {
  const [cards, setCards] = useState<Card[]>([]);
  const [epics, setEpics] = useState<Epic[]>([]);
  const [sprints, setSprints] = useState<Sprint[]>([]);
  const [programmes, setProgrammes] = useState<Programme[]>([]);

  async function load() {
    const [c, e, s] = await Promise.all([
      api.GET("/v1/spaces/{space_id}/cards", { params: { path: { space_id: spaceId } } }),
      api.GET("/v1/spaces/{space_id}/epics", { params: { path: { space_id: spaceId } } }),
      api.GET("/v1/spaces/{space_id}/sprints", { params: { path: { space_id: spaceId } } }),
    ]);
    if (c.data) setCards(c.data);
    if (e.data) setEpics(e.data);
    if (s.data) setSprints(s.data);
  }
  useEffect(() => {
    load();
    api.GET("/v1/programmes").then(({ data }) => data && setProgrammes(data));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [spaceId]);

  const segBy = (key: "epic_id" | "sprint_id") => {
    const out: Record<string, Seg> = {};
    for (const c of cards) {
      const id = c[key];
      if (!id) continue;
      const e = out[id] ?? { done: 0, doing: 0, todo: 0, total: 0 };
      e.total += 1;
      if (c.status === "done") e.done += 1;
      else if (c.status === "doing") e.doing += 1;
      else e.todo += 1;
      out[id] = e;
    }
    return out;
  };
  const epicCounts = useMemo(() => segBy("epic_id"), [cards]);
  const sprintCounts = useMemo(() => segBy("sprint_id"), [cards]);
  const activeSprint = currentSprint(sprints);
  const backlog = cards.filter((c) => !c.sprint_id).length;

  return (
    <div className="overview">
      <div className="ov-top">
        <div className="ov-stats">
          <span className="ov-stat">
            <b>{cards.length}</b> {t("cards")}
          </span>
          <span className="ov-stat">
            <b>{epics.length}</b> {t("epics")}
          </span>
          <span className="ov-stat">
            <b>{sprints.length}</b> {t("sprints")}
          </span>
          <span className="ov-stat">
            <b>{backlog}</b> {t("in backlog")}
          </span>
        </div>
        <button className="open-board" onClick={() => onOpenBoard({})}>
          <Icon name="grid" size={15} /> {t("Open board")}
        </button>
      </div>

      {activeSprint && (
        <div
          className="active-sprint card"
          onClick={() => onOpenBoard({ sprint: activeSprint.id })}
        >
          <div className="as-head">
            <span className="as-badge">
              <Icon name="calendar" size={13} /> {t("Current sprint")}
            </span>
            <span className="as-name">{activeSprint.name}</span>
            <span className="sprint-dates">
              {fmtRange(activeSprint.starts_on, activeSprint.ends_on)}
            </span>
            <span className="as-open">
              {t("Open")} <Icon name="chevronRight" size={14} />
            </span>
          </div>
          {activeSprint.goal && <div className="as-goal">{activeSprint.goal}</div>}
          <SegBar seg={sprintCounts[activeSprint.id] ?? { done: 0, doing: 0, todo: 0, total: 0 }} />
        </div>
      )}

      <div className="section">
        <EpicsManager
          spaceId={spaceId}
          epics={epics}
          programmes={programmes}
          counts={epicCounts}
          onChange={load}
          onOpen={(id) => onOpenBoard({ epic: id })}
        />
      </div>

      <div className="section">
        <SprintsManager
          spaceId={spaceId}
          sprints={sprints}
          counts={sprintCounts}
          onChange={load}
          onOpen={(id) => onOpenBoard({ sprint: id })}
        />
      </div>

      <SprintHistory
        sprints={sprints}
        cards={cards}
        onOpen={(id) => onOpenBoard({ sprint: id })}
      />
    </div>
  );
}

// Past sprints with what they *delivered* (done cards keep their sprint tag, so
// this is accurate even though incomplete cards were moved out on completion),
// plus a velocity trend.
function SprintHistory({
  sprints,
  cards,
  onOpen,
}: {
  sprints: Sprint[];
  cards: Card[];
  onOpen: (id: string) => void;
}) {
  const done = sprints
    .filter((s) => s.status === "completed")
    .sort((a, b) => (a.ends_on ?? "").localeCompare(b.ends_on ?? ""));
  if (done.length === 0) return null;

  const rows = done.map((s) => {
    const delivered = cards.filter((c) => c.sprint_id === s.id && c.status === "done");
    return {
      sprint: s,
      cards: delivered.length,
      pts: delivered.reduce((n, c) => n + (c.estimate ?? 0), 0),
    };
  });
  const anyPts = rows.some((r) => r.pts > 0);
  const metric = (r: (typeof rows)[number]) => (anyPts ? r.pts : r.cards);
  const peak = Math.max(1, ...rows.map(metric));
  const avg = Math.round(rows.reduce((n, r) => n + metric(r), 0) / rows.length);

  return (
    <div className="section">
      <div className="epics-manager card">
        <div className="em-head">
          <h3>
            <Icon name="calendar" size={15} /> {t("Sprint history")}
          </h3>
          <span className="faint" style={{ fontSize: 12.5 }}>
            {t("velocity ~{avg} {unit}/sprint", { avg, unit: anyPts ? t("pts") : t("cards") })}
          </span>
        </div>

        <div className="velocity-bars">
          {rows.map((r) => (
            <button
              key={r.sprint.id}
              className="vel-bar"
              title={`${r.sprint.name}: ${metric(r)} ${anyPts ? t("pts") : t("cards")}`}
              onClick={() => onOpen(r.sprint.id)}
            >
              <span className="vel-val">{metric(r)}</span>
              <span className="vel-track">
                <span
                  className="vel-fill"
                  style={{ height: `${Math.round((metric(r) / peak) * 96) + 4}px` }}
                />
              </span>
              <span className="vel-label">{r.sprint.name}</span>
            </button>
          ))}
        </div>

        <ul className="epic-list">
          {rows
            .slice()
            .reverse()
            .map((r) => (
              <li key={r.sprint.id} className="sprint-row">
                <span className="epic-name" style={{ fontWeight: 600 }}>
                  {r.sprint.name}
                </span>
                <span className="sprint-dates">
                  {fmtRange(r.sprint.starts_on, r.sprint.ends_on)}
                </span>
                <span className="row-count" style={{ minWidth: 120 }}>
                  {tn("{n} card", "{n} cards", r.cards)}
                  {anyPts ? ` · ${r.pts} ${t("pts")}` : ""} {t("delivered")}
                </span>
                <button className="ghost open-btn" onClick={() => onOpen(r.sprint.id)}>
                  {t("Open")} <Icon name="chevronRight" size={13} />
                </button>
              </li>
            ))}
        </ul>
      </div>
    </div>
  );
}

// Inline "+ Add a card" affordance (Trello-style): expands to an input that
// creates in whatever context the caller wires up, and stays open for rapid add.
function QuickAdd({
  onAdd,
  label = t("Add a card"),
}: {
  onAdd: (title: string) => void;
  label?: string;
}) {
  const [adding, setAdding] = useState(false);
  const [val, setVal] = useState("");
  const submit = () => {
    const t = val.trim();
    if (t) {
      onAdd(t);
      setVal("");
    }
  };
  if (!adding) {
    return (
      <button className="col-add-btn" onClick={() => setAdding(true)}>
        <Icon name="plus" size={14} /> {label}
      </button>
    );
  }
  return (
    <div className="col-add">
      <textarea
        autoFocus
        rows={2}
        value={val}
        placeholder={t("Card title…")}
        onChange={(e) => setVal(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.shiftKey) {
            e.preventDefault();
            submit();
          } else if (e.key === "Escape") {
            setAdding(false);
            setVal("");
          }
        }}
      />
      <div className="col-add-actions">
        <button onClick={submit}>{t("Add")}</button>
        <button
          className="ghost"
          onClick={() => {
            setAdding(false);
            setVal("");
          }}
        >
          {t("Cancel")}
        </button>
      </div>
    </div>
  );
}

function Column({
  id,
  label,
  count,
  compact,
  onAdd,
  children,
}: {
  id: string;
  label: string;
  count: number;
  compact?: boolean;
  onAdd?: (title: string) => void;
  children: React.ReactNode;
}) {
  const { setNodeRef, isOver } = useDroppable({ id });
  return (
    <div
      ref={setNodeRef}
      className={"column" + (isOver ? " over" : "") + (compact ? " compact" : "")}
    >
      <div className="column-head">
        <h3>{label}</h3>
        <span className="col-count">{count}</span>
      </div>
      {children}
      {onAdd && <QuickAdd onAdd={onAdd} />}
    </div>
  );
}

function CardChip({
  card,
  epic,
  assignee,
  hideEpic,
  selected,
  onToggleSelect,
  onOpen,
}: {
  card: Card;
  epic?: Epic;
  assignee: string | null;
  hideEpic?: boolean;
  selected?: boolean;
  onToggleSelect?: () => void;
  onOpen: () => void;
}) {
  const { attributes, listeners, setNodeRef, transform, isDragging } = useDraggable({
    id: card.id,
  });
  const s = swatch(epic?.color);
  const style: React.CSSProperties = {
    ...(transform
      ? { transform: `translate(${transform.x}px, ${transform.y}px)` }
      : {}),
    borderLeftColor: epic ? s.solid : "transparent",
    opacity: isDragging ? 0.4 : 1,
  };
  const labels = card.labels ?? [];
  const checklist = card.checklist ?? [];
  const checked = checklist.filter((i) => i.done).length;
  const due = dueMeta(card.due_date, card.status === "done");
  const hasEstimate = card.estimate != null;
  const prio = PRIO[card.priority ?? 0];
  const hasMeta =
    (epic && !hideEpic) ||
    assignee ||
    due ||
    hasEstimate ||
    prio ||
    checklist.length > 0 ||
    (card.description?.length ?? 0) > 0;
  return (
    <div
      ref={setNodeRef}
      style={style}
      className={"chip" + (selected ? " selected" : "")}
      onClick={onOpen}
      {...listeners}
      {...attributes}
    >
      {onToggleSelect && (
        <button
          className={"chip-select" + (selected ? " on" : "")}
          title={selected ? t("Deselect") : t("Select")}
          onPointerDown={(e) => e.stopPropagation()}
          onClick={(e) => {
            e.stopPropagation();
            onToggleSelect();
          }}
        >
          {selected && <Icon name="check" size={12} />}
        </button>
      )}
      {labels.length > 0 && (
        <div className="chip-labels">
          {labels.map((l, i) => {
            const ls = swatch(l.color);
            return (
              <span
                key={i}
                className="label-pill"
                style={{ background: ls.soft, color: ls.ink }}
                title={l.text}
              >
                <span className="label-dot" style={{ background: ls.solid }} />
                {l.text}
              </span>
            );
          })}
        </div>
      )}
      <div className="chip-title">{card.title}</div>
      {hasMeta && (
        <div className="chip-meta">
          {prio && (
            <span className="prio-flag" style={{ color: prio.color }} title={t("{label} priority", { label: t(prio.label) })}>
              <Icon name="flag" size={12} />
            </span>
          )}
          {epic && !hideEpic && <EpicChip epic={epic} small />}
          {hasEstimate && (
            <span className="pts-badge" title={t("Estimate (points)")}>
              {card.estimate}
            </span>
          )}
          {due && (
            <span className={"card-badge due " + due.cls} title={t("Due date")}>
              <Icon name="calendar" size={12} /> {due.label}
            </span>
          )}
          {checklist.length > 0 && (
            <span
              className={"card-badge" + (checked === checklist.length ? " done" : "")}
              title={t("Checklist")}
            >
              <Icon name="checkSquare" size={12} /> {checked}/{checklist.length}
            </span>
          )}
          {(card.description?.length ?? 0) > 0 && (
            <span className="card-badge" title={t("Has a description")}>
              <Icon name="file" size={12} />
            </span>
          )}
          <span className="chip-spacer" />
          {assignee && <Avatar name={assignee} />}
        </div>
      )}
    </div>
  );
}

// ---------------------------------------------------------------------------

function CardDrawer({
  card,
  epics,
  sprints,
  members,
  onPatch,
  onDelete,
  onClose,
}: {
  card: Card;
  epics: Epic[];
  sprints: Sprint[];
  members: Member[];
  onPatch: (patch: Partial<Card>) => void;
  onDelete: () => void;
  onClose: () => void;
}) {
  const [title, setTitle] = useState(card.title);
  const [editingDesc, setEditingDesc] = useState(false);
  useEffect(() => setTitle(card.title), [card.id, card.title]);

  return (
    <div className="drawer-scrim" onClick={onClose}>
      <aside className="drawer" onClick={(e) => e.stopPropagation()}>
        <div className="drawer-head">
          <select
            className="status-select"
            value={card.status}
            onChange={(e) => onPatch({ status: e.target.value })}
          >
            {COLUMNS.map((c) => (
              <option key={c.key} value={c.key}>
                {t(c.label)}
              </option>
            ))}
          </select>
          <button className="btn-icon" onClick={onClose} title={t("Close")}>
            <Icon name="close" size={18} />
          </button>
        </div>

        <input
          className="drawer-title"
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          onBlur={() => title.trim() && title !== card.title && onPatch({ title })}
          onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
        />

        <div className="drawer-fields">
          <label className="drawer-field">
            <span className="df-label">{t("Epic")}</span>
            <select
              value={card.epic_id ?? ""}
              onChange={(e) => onPatch({ epic_id: e.target.value || null })}
            >
              <option value="">{t("None")}</option>
              {epics.map((e) => (
                <option key={e.id} value={e.id}>
                  {e.title}
                </option>
              ))}
            </select>
          </label>
          <label className="drawer-field">
            <span className="df-label">{t("Sprint")}</span>
            <select
              value={card.sprint_id ?? ""}
              onChange={(e) => onPatch({ sprint_id: e.target.value || null })}
            >
              <option value="">{t("Backlog")}</option>
              {sprints.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.name}
                </option>
              ))}
            </select>
          </label>
          <label className="drawer-field">
            <span className="df-label">{t("Assignee")}</span>
            <select
              value={card.assignee_id ?? ""}
              onChange={(e) => onPatch({ assignee_id: e.target.value || null })}
            >
              <option value="">{t("Unassigned")}</option>
              {members.map((m) => (
                <option key={m.user_id} value={m.user_id}>
                  {m.display_name}
                </option>
              ))}
            </select>
          </label>
          <label className="drawer-field">
            <span className="df-label">{t("Due date")}</span>
            <input
              type="date"
              value={card.due_date ?? ""}
              onChange={(e) => onPatch({ due_date: e.target.value || null })}
            />
          </label>
          <label className="drawer-field est-field">
            <span className="df-label">{t("Points")}</span>
            <input
              type="number"
              min={0}
              placeholder="—"
              value={card.estimate ?? ""}
              onChange={(e) =>
                onPatch({
                  estimate: e.target.value === "" ? null : Number(e.target.value),
                })
              }
            />
          </label>
          <label className="drawer-field">
            <span className="df-label">{t("Priority")}</span>
            <select
              value={card.priority ?? 0}
              onChange={(e) => onPatch({ priority: Number(e.target.value) })}
            >
              <option value={0}>{t("None")}</option>
              <option value={1}>{t("Low")}</option>
              <option value={2}>{t("Medium")}</option>
              <option value={3}>{t("High")}</option>
              <option value={4}>{t("Urgent")}</option>
            </select>
          </label>
        </div>

        <LabelEditor
          labels={card.labels ?? []}
          onChange={(labels) => onPatch({ labels })}
        />

        <div className="drawer-section">
          <div className="df-label">{t("Description")}</div>
          {editingDesc ? (
            <PageEditor
              initial={card.description}
              onSave={(md) => {
                onPatch({ description: md });
                setEditingDesc(false);
              }}
              onCancel={() => setEditingDesc(false)}
            />
          ) : (
            <div className="drawer-desc" onClick={() => setEditingDesc(true)}>
              {card.description ? (
                <div className="prose">
                  <ReactMarkdown remarkPlugins={[remarkGfm]}>
                    {card.description}
                  </ReactMarkdown>
                </div>
              ) : (
                <span className="faint">{t("Add a description…")}</span>
              )}
            </div>
          )}
        </div>

        <ChecklistEditor
          items={card.checklist ?? []}
          onChange={(checklist) => onPatch({ checklist })}
        />

        <div className="drawer-foot">
          <button className="ghost danger" onClick={onDelete}>
            <Icon name="trash" size={15} /> {t("Delete card")}
          </button>
        </div>
      </aside>
    </div>
  );
}

const LABEL_COLORS = COLOR_KEYS;

function LabelEditor({
  labels,
  onChange,
}: {
  labels: Label[];
  onChange: (l: Label[]) => void;
}) {
  const [text, setText] = useState("");
  const [color, setColor] = useState(LABEL_COLORS[0]);

  function add() {
    onChange([...labels, { text: text.trim(), color }]);
    setText("");
  }

  return (
    <div className="drawer-section">
      <div className="df-label">{t("Labels")}</div>
      <div className="label-row">
        {labels.map((l, i) => {
          const ls = swatch(l.color);
          return (
            <span
              key={i}
              className="label-pill lg"
              style={{ background: ls.soft, color: ls.ink }}
            >
              <span className="label-dot" style={{ background: ls.solid }} />
              {l.text || l.color}
              <button
                className="label-x"
                title={t("Remove label")}
                onClick={() => onChange(labels.filter((_, j) => j !== i))}
              >
                <Icon name="close" size={12} />
              </button>
            </span>
          );
        })}
        {labels.length === 0 && <span className="faint">{t("No labels")}</span>}
      </div>
      <div className="label-add">
        <ColorDots value={color} onPick={setColor} />
        <input
          placeholder={t("Label text (optional)…")}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), add())}
        />
        <button className="ghost" type="button" onClick={add}>
          <Icon name="plus" size={13} /> {t("Add")}
        </button>
      </div>
    </div>
  );
}

function ChecklistEditor({
  items,
  onChange,
}: {
  items: ChecklistItem[];
  onChange: (i: ChecklistItem[]) => void;
}) {
  const [text, setText] = useState("");
  const done = items.filter((i) => i.done).length;

  function add() {
    if (!text.trim()) return;
    onChange([...items, { text: text.trim(), done: false }]);
    setText("");
  }
  const toggle = (i: number) =>
    onChange(items.map((it, j) => (j === i ? { ...it, done: !it.done } : it)));

  return (
    <div className="drawer-section">
      <div className="checklist-head">
        <span className="df-label">
          <Icon name="checkSquare" size={13} /> {t("Checklist")}
        </span>
        {items.length > 0 && (
          <span className="faint">
            {done}/{items.length}
          </span>
        )}
      </div>
      {items.length > 0 && (
        <div className="progress-bar" style={{ marginBottom: 10 }}>
          <span
            className="progress-fill"
            style={{
              width: `${items.length ? (done / items.length) * 100 : 0}%`,
              background: "var(--accent)",
            }}
          />
        </div>
      )}
      <ul className="checklist">
        {items.map((it, i) => (
          <li key={i} className={it.done ? "done" : ""}>
            <input type="checkbox" checked={it.done} onChange={() => toggle(i)} />
            <span className="cl-text">{it.text}</span>
            <button
              className="label-x"
              title={t("Remove item")}
              onClick={() => onChange(items.filter((_, j) => j !== i))}
            >
              <Icon name="close" size={12} />
            </button>
          </li>
        ))}
      </ul>
      <div className="label-add">
        <input
          placeholder={t("Add an item…")}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), add())}
        />
        <button className="ghost" type="button" onClick={add}>
          <Icon name="plus" size={13} /> {t("Add")}
        </button>
      </div>
    </div>
  );
}

// ---------------------------------------------------------------------------

const EMPTY_SEG: Seg = { done: 0, doing: 0, todo: 0, total: 0 };

function EpicsManager({
  spaceId,
  epics,
  programmes,
  counts,
  onChange,
  onOpen,
  onClose,
}: {
  spaceId: string;
  epics: Epic[];
  programmes: Programme[];
  counts?: Record<string, Seg>;
  onChange: () => void;
  onOpen?: (epicId: string) => void;
  onClose?: () => void;
}) {
  const toast = useToast();
  const [name, setName] = useState("");
  const [color, setColor] = useState(COLOR_KEYS[0]);

  async function create(e: FormEvent) {
    e.preventDefault();
    if (!name.trim()) return;
    const { error } = await api.POST("/v1/spaces/{space_id}/epics", {
      params: { path: { space_id: spaceId } },
      body: { title: name, color },
    });
    if (error) toast(msg(error), "error");
    else {
      setName("");
      onChange();
      toast(t("Epic created"));
    }
  }

  async function update(ep: Epic, patch: Partial<Epic>) {
    const next = { ...ep, ...patch };
    const { error } = await api.PUT("/v1/epics/{epic_id}", {
      params: { path: { epic_id: ep.id } },
      body: {
        title: next.title,
        description: next.description,
        color: next.color,
        status: next.status,
        position: next.position,
        programme_id: next.programme_id ?? null,
      },
    });
    if (error) toast(msg(error), "error");
    else onChange();
  }

  async function remove(ep: Epic) {
    await api.DELETE("/v1/epics/{epic_id}", { params: { path: { epic_id: ep.id } } });
    onChange();
    toast(t("Epic deleted"));
  }

  return (
    <div className="epics-manager card">
      <div className="em-head">
        <h3>
          <Icon name="layout" size={15} /> {t("Epics")}
        </h3>
        {onClose && (
          <button className="btn-icon" onClick={onClose} title={t("Close")}>
            <Icon name="close" size={16} />
          </button>
        )}
      </div>

      <ul className="epic-list">
        {epics.map((ep) => {
          const c = counts?.[ep.id] ?? EMPTY_SEG;
          return (
            <li key={ep.id} className="epic-row">
              <ColorDots value={ep.color} onPick={(c) => update(ep, { color: c })} />
              <input
                className="epic-name"
                defaultValue={ep.title}
                onBlur={(e) =>
                  e.target.value.trim() &&
                  e.target.value !== ep.title &&
                  update(ep, { title: e.target.value })
                }
              />
              {programmes.length > 0 && (
                <select
                  className="epic-programme"
                  value={ep.programme_id ?? ""}
                  onChange={(e) => update(ep, { programme_id: e.target.value || null })}
                  title={t("Rolls up into a programme")}
                >
                  <option value="">▲ {t("no programme")}</option>
                  {programmes.map((p) => (
                    <option key={p.id} value={p.id}>
                      ▲ {p.name}
                    </option>
                  ))}
                </select>
              )}
              <select
                className="epic-status"
                value={ep.status}
                onChange={(e) => update(ep, { status: e.target.value })}
              >
                {EPIC_STATUS.map((s) => (
                  <option key={s.key} value={s.key}>
                    {t(s.label)}
                  </option>
                ))}
              </select>
              {onOpen && (
                <>
                  <SegBar seg={c} />
                  <span className="row-count">
                    {c.done}/{c.total}
                  </span>
                  <button
                    className="ghost open-btn"
                    title={t("Open this epic on the board")}
                    onClick={() => onOpen(ep.id)}
                  >
                    {t("Open")} <Icon name="chevronRight" size={13} />
                  </button>
                </>
              )}
              <button className="ghost chip-x" title={t("Delete epic")} onClick={() => remove(ep)}>
                <Icon name="trash" size={14} />
              </button>
            </li>
          );
        })}
        {epics.length === 0 && (
          <li className="faint">{t("No epics yet — add one to group cards by theme.")}</li>
        )}
      </ul>

      <form onSubmit={create} className="epic-create">
        <ColorDots value={color} onPick={setColor} />
        <input
          placeholder={t("New epic name…")}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <button type="submit">
          <Icon name="plus" size={14} /> {t("Add epic")}
        </button>
      </form>
    </div>
  );
}

function SprintsManager({
  spaceId,
  sprints,
  counts,
  onChange,
  onOpen,
  onClose,
}: {
  spaceId: string;
  sprints: Sprint[];
  counts?: Record<string, Seg>;
  onChange: () => void;
  onOpen?: (sprintId: string) => void;
  onClose?: () => void;
}) {
  const toast = useToast();
  const [name, setName] = useState("");
  const [starts, setStarts] = useState("");
  const [ends, setEnds] = useState("");

  async function create(e: FormEvent) {
    e.preventDefault();
    if (!name.trim()) return;
    const { error } = await api.POST("/v1/spaces/{space_id}/sprints", {
      params: { path: { space_id: spaceId } },
      body: {
        name,
        starts_on: starts || null,
        ends_on: ends || null,
      },
    });
    if (error) toast(msg(error), "error");
    else {
      setName("");
      setStarts("");
      setEnds("");
      onChange();
      toast(t("Sprint created"));
    }
  }

  async function update(sp: Sprint, patch: Partial<Sprint>) {
    const next = { ...sp, ...patch };
    const { error } = await api.PUT("/v1/sprints/{sprint_id}", {
      params: { path: { sprint_id: sp.id } },
      body: {
        name: next.name,
        goal: next.goal,
        status: next.status,
        starts_on: next.starts_on ?? null,
        ends_on: next.ends_on ?? null,
        position: next.position,
      },
    });
    if (error) toast(msg(error), "error");
    else onChange();
  }

  async function remove(sp: Sprint) {
    await api.DELETE("/v1/sprints/{sprint_id}", {
      params: { path: { sprint_id: sp.id } },
    });
    onChange();
    toast(t("Sprint deleted"));
  }

  return (
    <div className="epics-manager card">
      <div className="em-head">
        <h3>
          <Icon name="calendar" size={15} /> {t("Sprints")}
        </h3>
        {onClose && (
          <button className="btn-icon" onClick={onClose} title={t("Close")}>
            <Icon name="close" size={16} />
          </button>
        )}
      </div>

      <ul className="epic-list">
        {sprints.map((sp) => {
          const c = counts?.[sp.id] ?? EMPTY_SEG;
          return (
            <li key={sp.id} className="sprint-row">
              <input
                className="epic-name"
                defaultValue={sp.name}
                onBlur={(e) =>
                  e.target.value.trim() &&
                  e.target.value !== sp.name &&
                  update(sp, { name: e.target.value })
                }
              />
              {isCurrentSprint(sp) && <span className="current-badge">{t("Current")}</span>}
              <span className="sprint-dates">{fmtRange(sp.starts_on, sp.ends_on)}</span>
              <select
                className="epic-status"
                value={sp.status}
                onChange={(e) => update(sp, { status: e.target.value })}
              >
                {SPRINT_STATUS.map((s) => (
                  <option key={s.key} value={s.key}>
                    {t(s.label)}
                  </option>
                ))}
              </select>
              {onOpen && (
                <>
                  <SegBar seg={c} />
                  <span className="row-count">
                    {c.done}/{c.total}
                  </span>
                  <button
                    className="ghost open-btn"
                    title={t("Open this sprint on the board")}
                    onClick={() => onOpen(sp.id)}
                  >
                    {t("Open")} <Icon name="chevronRight" size={13} />
                  </button>
                </>
              )}
              <button className="ghost chip-x" title={t("Delete sprint")} onClick={() => remove(sp)}>
                <Icon name="trash" size={14} />
              </button>
            </li>
          );
        })}
        {sprints.length === 0 && (
          <li className="faint">{t("No sprints yet — this space runs as plain kanban.")}</li>
        )}
      </ul>

      <form onSubmit={create} className="sprint-create">
        <input
          placeholder={t("New sprint name…")}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <input
          type="date"
          value={starts}
          onChange={(e) => setStarts(e.target.value)}
          title={t("Start date")}
        />
        <input
          type="date"
          value={ends}
          onChange={(e) => setEnds(e.target.value)}
          title={t("End date")}
        />
        <button type="submit">
          <Icon name="plus" size={14} /> {t("Add sprint")}
        </button>
      </form>
    </div>
  );
}

function ColorDots({
  value,
  onPick,
}: {
  value: string;
  onPick: (c: string) => void;
}) {
  return (
    <span className="color-dots">
      {COLOR_KEYS.map((k) => (
        <button
          key={k}
          type="button"
          className={"color-dot" + (k === value ? " on" : "")}
          style={{ background: EPIC_COLORS[k].solid }}
          title={k}
          onClick={() => onPick(k)}
        />
      ))}
    </span>
  );
}

// Programme roadmap: the top of the nesting. Programmes are tenant-level and
// roll up epics (across spaces) with live card progress. Clicking an epic jumps
// to its space board.
import { useEffect, useMemo, useState, type FormEvent } from "react";
import { api } from "./api/client";
import type { components } from "./api/schema";
import { Icon } from "./icons";
import { useToast } from "./toast";
import { msg } from "./util";
import { t, tn } from "./i18n";
import { EPIC_COLORS, swatch, fmtRange } from "./board";
import { Select, DatePicker } from "./ui";

type Programme = components["schemas"]["Programme"];
type RoadmapEpic = components["schemas"]["RoadmapEpic"];

const COLOR_KEYS = Object.keys(EPIC_COLORS);
// Labels are English keys; translated at render via t(st.label).
const PROG_STATUS: { key: string; label: string; dot: string }[] = [
  { key: "planned", label: "Planned", dot: "var(--status-neutral)" },
  { key: "active", label: "Active", dot: "var(--status-active)" },
  { key: "done", label: "Done", dot: "var(--status-done)" },
];

function pct(done: number, total: number) {
  return total === 0 ? 0 : Math.round((done / total) * 100);
}

export function RoadmapView({
  onOpenSpace,
}: {
  onOpenSpace: (spaceId: string) => void;
}) {
  const toast = useToast();
  const [programmes, setProgrammes] = useState<Programme[]>([]);
  const [epics, setEpics] = useState<RoadmapEpic[]>([]);
  const [err, setErr] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [name, setName] = useState("");
  const [color, setColor] = useState(COLOR_KEYS[3]);
  const [starts, setStarts] = useState("");
  const [ends, setEnds] = useState("");

  async function load() {
    const [p, r] = await Promise.all([
      api.GET("/v1/programmes"),
      api.GET("/v1/programmes/roadmap"),
    ]);
    if (p.data) setProgrammes(p.data);
    else setErr(msg(p.error));
    if (r.data) setEpics(r.data);
  }
  useEffect(() => {
    load();
  }, []);

  const epicsByProgramme = useMemo(() => {
    const m = new Map<string, RoadmapEpic[]>();
    for (const e of epics) {
      if (!e.programme_id) continue;
      const list = m.get(e.programme_id) ?? [];
      list.push(e);
      m.set(e.programme_id, list);
    }
    return m;
  }, [epics]);

  async function create(e: FormEvent) {
    e.preventDefault();
    if (!name.trim()) return;
    const { error } = await api.POST("/v1/programmes", {
      body: { name, color, starts_on: starts || null, ends_on: ends || null },
    });
    if (error) toast(msg(error), "error");
    else {
      setName("");
      setStarts("");
      setEnds("");
      setCreating(false);
      load();
      toast(t("Programme created"));
    }
  }

  async function update(p: Programme, patch: Partial<Programme>) {
    const next = { ...p, ...patch };
    const { error } = await api.PUT("/v1/programmes/{programme_id}", {
      params: { path: { programme_id: p.id } },
      body: {
        name: next.name,
        description: next.description,
        color: next.color,
        status: next.status,
        starts_on: next.starts_on ?? null,
        ends_on: next.ends_on ?? null,
        position: next.position,
      },
    });
    if (error) toast(msg(error), "error");
    else load();
  }

  async function remove(p: Programme) {
    await api.DELETE("/v1/programmes/{programme_id}", {
      params: { path: { programme_id: p.id } },
    });
    load();
    toast(t("Programme deleted"));
  }

  return (
    <div className="content wide">
      <div className="page-head">
        <div className="title-row">
          <h1>{t("Roadmap")}</h1>
        </div>
        <div className="head-actions">
          <button onClick={() => setCreating((c) => !c)}>
            <Icon name="plus" size={15} /> {t("New programme")}
          </button>
        </div>
      </div>
      <p className="sub">
        {t(
          "Programmes group work across spaces. Link epics to a programme from a board's Epics panel to see them roll up here.",
        )}
      </p>

      {creating && (
        <form onSubmit={create} className="card prog-create">
          <div className="color-dots">
            {COLOR_KEYS.map((k) => (
              <button
                key={k}
                type="button"
                className={"color-dot" + (k === color ? " on" : "")}
                style={{ background: EPIC_COLORS[k].solid }}
                title={k}
                onClick={() => setColor(k)}
              />
            ))}
          </div>
          <input
            placeholder={t("Programme name…")}
            value={name}
            onChange={(e) => setName(e.target.value)}
            autoFocus
          />
          <DatePicker value={starts} onChange={(v) => setStarts(v ?? "")} ariaLabel={t("Start")} placeholder={t("Start")} />
          <DatePicker value={ends} onChange={(v) => setEnds(v ?? "")} ariaLabel={t("End")} placeholder={t("End")} />
          <button type="submit">{t("Create")}</button>
        </form>
      )}

      {programmes.length === 0 && !creating && (
        <div className="empty">
          <span className="em-ic">
            <Icon name="target" size={22} />
          </span>
          <div>{t("No programmes yet.")}</div>
          <div className="faint">{t("Create one to roll up epics across your spaces.")}</div>
        </div>
      )}

      <div className="roadmap">
        {programmes.map((p) => {
          const es = epicsByProgramme.get(p.id) ?? [];
          const total = es.reduce((n, e) => n + e.total, 0);
          const done = es.reduce((n, e) => n + e.done, 0);
          const s = swatch(p.color);
          return (
            <div className="prog-card card" key={p.id} style={{ borderTopColor: s.solid }}>
              <div className="prog-head">
                <span className="prog-dot" style={{ background: s.solid }} />
                <input
                  className="prog-name"
                  defaultValue={p.name}
                  onBlur={(e) =>
                    e.target.value.trim() &&
                    e.target.value !== p.name &&
                    update(p, { name: e.target.value })
                  }
                />
                <Select
                  className="epic-status"
                  value={p.status}
                  ariaLabel={t("Status")}
                  onChange={(v) => update(p, { status: v })}
                  options={PROG_STATUS.map((st) => ({ value: st.key, label: t(st.label), dot: st.dot }))}
                />
                <button className="ghost chip-x" title={t("Delete programme")} onClick={() => remove(p)}>
                  <Icon name="trash" size={14} />
                </button>
              </div>

              <div className="prog-meta">
                <span className="sprint-dates">
                  <Icon name="calendar" size={12} /> {fmtRange(p.starts_on, p.ends_on)}
                </span>
                <span className="prog-rollup">
                  {t("{done}/{total} cards", { done, total })} · {tn("{n} epic", "{n} epics", es.length)}
                </span>
              </div>
              <div className="progress-bar big">
                <div
                  className="progress-fill"
                  style={{ width: `${pct(done, total)}%`, background: s.solid }}
                />
              </div>

              <ul className="prog-epics">
                {es.map((e) => {
                  const es2 = swatch(e.color);
                  return (
                    <li
                      key={e.epic_id}
                      className="prog-epic"
                      onClick={() => onOpenSpace(e.space_id)}
                      title={t("Open {name}", { name: e.space_name })}
                    >
                      <span className="epic-dot" style={{ background: es2.solid }} />
                      <span className="prog-epic-title">{e.title}</span>
                      <span className="prog-epic-space">{e.space_name}</span>
                      <span className="progress-bar">
                        <span
                          className="progress-fill"
                          style={{ width: `${pct(e.done, e.total)}%`, background: es2.solid }}
                        />
                      </span>
                      <span className="prog-epic-count">
                        {e.done}/{e.total}
                      </span>
                    </li>
                  );
                })}
                {es.length === 0 && (
                  <li className="faint prog-empty">{t("No epics linked yet.")}</li>
                )}
              </ul>
            </div>
          );
        })}
      </div>
      {err && <div className="err">{err}</div>}
    </div>
  );
}

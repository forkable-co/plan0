# Sprint UX gaps — backlog

Gap analysis of plan0's sprint functionality vs Linear (cycles) and Notion
(sprints), ranked by UI/UX impact. Working list; tick items as they land.

Reference: Linear [cycle graph](https://linear.app/docs/cycle-graph); Notion
[sprint tracking](https://www.notion.com/help/guides/sprints-simplified-notions-sprint-tracking-system).

## What plan0 already does well
Sprint header band (name · dates · days-left colouring · goal · progress),
backlog drag-to-plan, context-aware "+ Add a card", good card affordances, and an
overview roll-up. Solid v1; gaps are in planning rigor, trajectory, and
end-of-sprint ritual.

## Ranked gaps

1. [x] **End-of-sprint close-out flow** — *high / med.* Done: "Complete sprint"
   from the header opens a dialog (summary + move incomplete → next sprint /
   backlog / keep), marks it completed, and follows the work. `POST
   /v1/sprints/{id}/complete`.
2. [x] **Trajectory / burndown** — *high / med-high.* Done via a **status-change
   event log** (`card_events`, written in-tx on every card change). `GET
   /v1/sprints/{id}/burndown` replays it into a time series; the sprint view shows
   an SVG burndown (ideal vs actual, points or cards, today marker). No backfill —
   it accrues from deploy. The log also sets up an activity feed later.
3. [x] **Estimates / capacity** — *high / med.* Done: cards have a points estimate
   (drawer field + face badge). Sprint header shows done/committed points and a
   velocity figure (avg delivered points over completed sprints), flagged when the
   sprint is over that capacity.
4. [x] **"Active" derived from dates, not a manual status** — *med / low.* Done:
   the current sprint is the one whose date range contains today (manual "active"
   status kept as a fallback/override). Removes the drift between dates and status.
5. [x] **Segmented progress bar** — *med / low.* Done: sprint & epic bars now split
   into done / in-progress / to-do so the sprint's shape is visible at a glance.
6. [x] **Auto-recurring sprints** — *med / med.* Done (folded into close-out): the
   Complete-sprint dialog can "start the next sprint" — it creates the following
   sprint dated to follow on (same length, name auto-incremented) and carries the
   open cards into it.
7. [x] **Bulk sprint planning** — *med / med.* Done: select cards (hover checkbox)
   → a floating bar bulk-moves them to a sprint or the backlog in one action.
8. [x] **Sprint history / velocity view** — *med / med.* Done: a Sprint history
   section on the overview — a velocity bar chart + a list of completed sprints
   with what each *delivered* (cards/points), each opening its board. (Reports
   delivered work, since incomplete cards are moved out on completion.)
9. [x] **Prioritized backlog** — *med / med.* Done: cards have a priority (none →
   urgent) with a coloured flag on the face; columns/backlog sort by priority then
   position. (Manual drag-ranking within a column is a later nicety.)
10. [ ] **Keyboard shortcuts** — *med / higher.* Linear's speed comes from this;
    plan0 is mouse-driven.

Minor: WIP/column limits; card face doesn't show its sprint in the "All work" view.

# Product brief — NGO back-office tooling (working title: *Forkable Ops*)

> **Status:** Draft v0.1 — derived from the capability-prioritisation exercise
> (see the live matrix + the ranking it produced, 2026-12-08). Everything below
> the "Open questions" line depends on answers only the founders have; treat the
> thesis as provisional until those are filled.

## 1. Why this exists

Cash-starved NGOs in the health & social sector need the same back-office
tooling everyone else does — projects, boards, docs, a way to collaborate with
staff, volunteers and funders — but the market fails them specifically:

- **SaaS paywalls the governance they most need.** The one thing an NGO cannot
  compromise on — walling off HR, safeguarding and client/beneficiary data —
  sits behind the *highest* paid tiers (Notion Business, Confluence Standard,
  Linear Business). Per-seat pricing then punishes every volunteer they add.
- **The free/open options that *do* give granular permissions** (OpenProject,
  Nextcloud) are heavy, dated, and hard to run on a tiny budget.
- **The modern open tools** (Plane, Docmost, AFFiNE) are either open-core —
  gating permissions and SSO even on self-host — or immature/abandoned.

So an NGO's realistic choices today are: pay money they don't have, expose data
they mustn't, or run janky infrastructure they can't maintain. That is the gap.

## 2. The wedge (from the ranking)

The prioritisation put two capabilities at the top, both **Must** and both the
**largest free-coverage gap**:

1. **Granular permissions** (page / space / project level) — score 9
2. **Private areas / member groups** — score 9
3. **Guest / external sharing** — score 6 (Must)

The product's distinguishing promise is therefore **access governance done
right, for free**: fine-grained, role-based, group-aware permissions; genuinely
private areas; and safe, scoped external sharing — with **no seat caps and no
paywall**, on software the NGO (or Forkable) can self-host cheaply.

Everything else is either table stakes we must match, or deliberately out of
scope for v1 (below).

## 3. Scope

### In scope for v1 (MVP)
- **Projects + tasks/issues + Kanban boards** *(Must — table stakes)*
- **Lightweight docs / wiki** with templates and version history — **not**
  real-time co-editing *(ranked Should/Could; keep it simple)*
- **The wedge, done excellently:** spaces/projects with granular roles; private
  spaces; **member groups**; scoped **guest/external** sharing
- **Runs on a cheap box** — a hard constraint, not a nice-to-have *(Should ×
  High-gap)*
- **Web app**, **import/export (no lock-in)**, **API/webhooks** *(all Must)*
- **Free, open-source, no caps, no feature paywall** *(absolute)*

### Explicitly out of scope for v1
Deprioritised in the ranking *and* the main sources of multi-year build risk:
- Real-time collaborative document editing
- Structured databases / relations / rollups (Notion-style)
- Offline / local-first sync
- Whiteboard / infinite canvas *(Should, but hard — revisit post-v1)*
- Native chat/messaging
- Native mobile apps
- **SSO / SAML** *(Should — target v1.x; NGOs rarely federate early)*
- AI features

This boundary is the whole point: by cutting the hard, low-priority features we
keep v1 small enough to actually ship.

## 4. Build vs. harden (the crux)

The table-stakes features are solved by existing FOSS. The **wedge is not** — and
critically:

- **Hardening a modern open-core base (Plane, Docmost)** means re-implementing
  the exact permission/SSO features those projects *monetise*. Allowed under
  AGPL, but adversarial to upstream and a maintenance treadmill.
- **Hardening a base that already has free granular perms (OpenProject,
  Nextcloud)** inherits those perms — but also the weight and datedness we
  explicitly ranked against ("light to self-host").
- **Greenfield** gives full control of the permission model and a lightweight
  footprint, at the highest build cost — but that cost is bounded *because the
  hard features above are out of scope.*

**Recommendation:** do **not** greenfield a Notion, and do **not** fork a
paywalled base. The next step is a **time-boxed (~1 week) technical spike** to
choose between: (a) a permissively-licensed lightweight base that nails table
stakes + a bespoke access-governance layer, vs (b) a deliberately-small
greenfield. Candidates to evaluate: Taiga, Vikunja, Plane (AGPL), a Nextcloud-app
approach, or greenfield. Decide base-vs-build on evidence, not now. **Filter:** the base must
not preclude multi-tenancy (see §5).

## 5. Delivery model — hybrid (decided), sequenced

**Decision:** offer **both** — a Forkable-Ltd-managed multi-tenant instance
*and* a self-host option — matching the README's two-entity model (company hosts
+ funds the commons; code is the no-lock-in guarantee) while honouring the high
"light to self-host" ranking.

**But hybrid is the goal, not the v1 build.** Building both delivery paths at
once roughly doubles the surface. The discipline that gives hybrid without the
double cost:

- **Architect multi-tenant from day one.** Tenant is a first-class concept; a
  well-built multi-tenant app runs a *single* tenant trivially. Retrofitting
  tenancy later is the expensive mistake.
- **Harden and launch ONE path first.** Recommended: **self-host / single-tenant
  first** — simplest to operate (no managed billing/isolation to run yet),
  proves the permission wedge, is dogfoodable, and is ethos-consistent. The
  **managed multi-tenant** offering becomes milestone 2 on the same tenancy
  primitives.
- Consequence for §4: the chosen base must **not preclude multi-tenancy**. A
  base that bakes in single-org assumptions is disfavoured even if it nails
  table stakes.

This keeps both doors open while shipping something real first.

## 6. Relationship to the original goal

Building this does **not** make the founding team ready to work *now*. Keep a
disposable stopgap (OpenProject or a Notion trial) for current planning; this is
a separate product track, not a blocker for launch.

---

## Open questions (founders only — gate the conclusions above)

1. **care0 relationship.** Does this share users, domain, codebase or team with
   care0? Same NGOs? → Is this product #2, or a feature of care0?
2. **Target NGO profile.** Size, sub-sector (health vs social services), and
   technical capacity — will *they* run it, or will Forkable host for them?
3. ~~**Delivery model.**~~ **Resolved:** hybrid, multi-tenant architecture from
   day one, self-host/single-tenant launched first, managed second (see §5).
   Remaining sub-question: confirm self-host-first vs managed-first.
4. **Capacity & timeline.** Who builds it, how much time, and before or after
   Forkable's own launch?
5. **Dogfood?** Is this also the founders' own planning tool (user zero), or
   purely a product for others?

## Suggested next steps

1. Founders answer Q1–Q5.
2. Run the ~1-week base-vs-greenfield spike (§4) once Q3 is settled.
3. Turn this into a one-pager + a thin v1 feature list for the first build cycle.

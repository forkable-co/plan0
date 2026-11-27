# Founding Charter — Forkable Foundation

*Working name: "Forkable Foundation". This is a plain-language founding charter — a
statement of purpose, structure, and principles. It is **not** the legal
constitution; the formal constitution (incorporated society under the Incorporated
Societies Act 2022) is drafted separately from this charter and reviewed by a
lawyer. See [`../governance/CONSTITUTION-CHECKLIST.md`](../governance/CONSTITUTION-CHECKLIST.md).*

---

## 1. Purpose

The Forkable Foundation exists to **steward open-source software and open tools for
public benefit in Aotearoa New Zealand, especially across health and social
services, and to support the education and community around them.**

These purposes are written to be capable of qualifying as **charitable** (advancement
of education and community benefit), so that registration as a charity later is a
small amendment rather than a rewrite. Developing software is not a charitable
purpose on its own; our purpose is the public benefit the software enables.

The Foundation is **not for the financial gain of its members** — including Forkable
Ltd. Any surplus is applied only to these purposes.

## 2. The two-entity structure

Forkable is deliberately **two sibling entities, linked by agreements rather than
ownership**:

### Forkable Ltd — the trading company
- **Job:** commercial sustainability — earning the money that pays people and funds
  the commons.
- Owned by founders and staff; run by its directors.
- Sells hosting, support, migrations, consulting, and sovereign / on-prem
  deployments to PHOs and other organisations.
- Employs most of the developers and contributes code, staff time, and a set share
  of revenue to the project.
- **Does not** own the code, the project name, or the roadmap. It uses the software
  on the same open licence as everyone else.

### Forkable Foundation — the project society
- **Job:** stewardship — keeping the software open, trusted, and independent of any
  one vendor, including Forkable Ltd.
- Member-governed, with an **independent majority** on its committee.
- Holds the project name, trademarks, domains, and repositories; runs the roadmap,
  release process, and contribution rules.
- Takes grants, sponsorship, and donations; funds community work — documentation,
  training, events, security reviews.
- **Does not** sell commercial services in competition with its members, or benefit
  any member beyond market-rate dealings.

> **Why siblings, not parent/subsidiary:** independence is what lets PHOs, other
> vendors, and contributors trust the project. For a charity it is also a legal
> requirement — a charity may not exist to privately benefit a company or its
> directors.

## 3. What links the two entities

| Link | What it does |
| --- | --- |
| **Open licence (MPL-2.0)** | All code is released through the Foundation under [MPL-2.0](../LICENSE). Anyone — including competitors — can use and sell it. The company gets it on the same terms as everyone else. |
| **Contributor sign-off (DCO)** | Contributors certify they have the right to submit their code and keep their copyright. **No CLA** — so nobody, not even the Foundation, can later close or relicense the commons. |
| **Sponsorship agreement** | The company funds the Foundation in cash or staff time, publicly disclosed. Sponsorship buys no governance rights beyond ordinary membership. |
| **Service agreements** | When the Foundation needs paid work it can contract the company — or anyone — at **market rates**, approved only by conflict-free committee members and reported at the AGM. |
| **Trademark policy** | The Foundation sets the rules for using the "Forkable" name and marks, and applies them **equally to every member**, the company included. |

**How money moves:** customers pay the company → the company sponsors the Foundation
→ the Foundation spends on the commons. Grants and donations go directly to the
Foundation. Code flows openly to everyone.

## 4. Governance principles

1. **Independent majority.** The committee has a majority of members not employed by
   or acting for any single commercial member.
2. **Vote and seat caps.** No organisation (with its related parties) holds more than
   a set share of votes or committee seats; commercial members are capped in
   aggregate too.
3. **Open-licence lock.** Software is only ever released under an OSI-approved open
   licence. This clause is entrenched (high threshold, e.g. 75% of members, to
   change).
4. **Assets stay in the commons.** Trademarks, domains, and repositories cannot be
   transferred to a member or a commercial entity. On winding up, surplus assets go
   to a similar open-source not-for-profit (a charity, if the Foundation is
   registered).
5. **Strict conflicts.** Officers leave the room for any decision affecting their
   employer — especially contracts with Forkable Ltd.
6. **Transparency by default.** Minutes, financial statements, and roadmap decisions
   are published publicly.
7. **Separation of commercial and technical governance.** Day-to-day technical
   decisions are delegated to a steering group of maintainers under bylaws.

## 5. Membership

Three classes of member (fees optional / waivable):

- **Individuals** — contributors and community members.
- **User organisations** — PHOs, NGOs, iwi and community providers, social-sector
  agencies. Reserved representation considered.
- **Commercial organisations** — Forkable Ltd and other vendors, subject to the
  aggregate vote/seat cap.

Minimum 10 members required to incorporate. Current roster: `TBD`.

## 6. Phasing

| Stage | What happens |
| --- | --- |
| **1 — Company + informal project** | Stand up Forkable Ltd. Host the project under an existing fiscal host or keep it informal. Release code under MPL-2.0 from day one. |
| **2 — Form the society** | Once PHOs or outside contributors want a say, incorporate the Foundation and transfer the name, marks, and governance to it. |
| **3 — Charity status** | Register as a charity if grant funders need it. Take advice on the donor-controlled-charity rules first. |

Draft collateral in this repo supports **Stage 1 → 2**.

## 7. Guardrails recap (what keeps it honest)

- Company can't privately benefit from the charity.
- No CLA → no rug-pull relicensing.
- Trademark policy binds the company like everyone else.
- Related-party dealings at market rates, disclosed.
- Independent-majority board with vote/seat caps.

---

*This charter is a draft for discussion and legal review. It is not legal or tax
advice. The charity side especially warrants a session with an NZ firm that does
social-enterprise work (e.g. Parry Field). Decide up front whether you want charity
status from day one or a plain incorporated society first — that decision drives
most of the cost and complexity.*

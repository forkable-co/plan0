# Structure, guardrails & agreements

*Reference note for the Forkable two-entity hybrid. Draft — not legal or tax advice.*

## The structure in one picture

```
            CUSTOMERS                                   FUNDERS
         (PHOs, NGOs, agencies)                 (grants, sponsors, donors)
                 │                                         │
                 │ pay for hosting/support/services        │ give to
                 ▼                                         ▼
        ┌───────────────────┐   sponsorship (cash/time)  ┌───────────────────┐
        │   FORKABLE LTD     │ ─────────────────────────▶ │ FORKABLE FOUNDATION│
        │  (limited company) │   1 member seat (minority) │ (incorporated soc.)│
        │                    │ ◀───────────────────────── │                    │
        │  vendor / services │   market-rate paid work    │  open-source guard │
        │  employs devs      │                            │  holds name+marks  │
        └─────────┬──────────┘                            └─────────┬──────────┘
                  │                                                 │
                  │ contributes code + staff time                  │ releases code
                  ▼                                                 ▼
             ┌──────────────────────────────────────────────────────────┐
             │     OPEN-SOURCE COMMONS  ·  MPL-2.0  ·  DCO, no CLA        │
             │   everyone — company, PHOs, vendors, individuals — equal  │
             └──────────────────────────────────────────────────────────┘
```

The company is **one participant in the project, not its owner.**

## Why these forms

- **Limited company (Forkable Ltd):** familiar to investors and PHOs; a purpose
  clause in its constitution; B-Corp certification possible later. A co-operative
  company under the Co-operative Companies Act 1996 is an alternative if a co-op
  membership model is wanted, at the cost of investor familiarity.
- **Incorporated society (Forkable Foundation):** registers under the Incorporated
  Societies Act 2022; needs ≥10 members (individuals or organisations); suits a
  community/co-op governance model. Can register as a charity later for income-tax
  exemption and donor tax credits, at the cost of stricter scrutiny.

New Zealand has **no bespoke social-enterprise legal form**, so the hybrid combines
these two existing structures.

## Why the licence is MPL-2.0

The open licence is not a contract between the two entities — it is the terms on
which the Foundation releases code to *everyone*. The company receives it on exactly
the same terms as a PHO, a hobbyist, or a competitor. That is what turns "no vendor
lock-in" from a promise into something structural.

**MPL-2.0 (weak copyleft)** was chosen for an NZ health/social-sector commons:

- If someone changes the project's own files and distributes them, they must share
  those changes back — improvements return to the commons.
- They can still combine it with proprietary code in separate files — so it doesn't
  scare cautious government / PHO legal teams.

Alternatives considered: **Apache-2.0** (permissive, widest adoption, but a vendor
can wrap it without giving back) and **AGPL-3.0** (strongest anti-capture, but some
legal teams avoid it, slowing PHO/government adoption).

**Copyright stays with contributors via a DCO, with no CLA.** Because copyright is
spread across many people, nobody — not the company, not even the Foundation — can
later switch the project to a closed or source-available licence. This is the
structural defence against a "rug pull" (cf. HashiCorp/Terraform → OpenTofu,
Elastic/Elasticsearch).

### What the licence does *not* cover (so the other agreements exist)
- **Name and logo** → the trademark policy. A fork can copy the code but can't call
  itself "Forkable".
- **Customer data** → the company's service contracts (ownership and exit terms).
- **Documentation** → a separate licence, typically CC BY 4.0.

### Practical licence hygiene
- `LICENSE` file in every repository; SPDX identifiers in file headers.
- Check dependency licence compatibility (e.g. Apache-2.0 can't combine with
  GPLv2-only).
- Government-funded work: check **NZGOAL-SE**, NZ's framework for releasing publicly
  funded software as open source — funders may expect it.

## The inter-entity agreements (checklist)

- [ ] **Open licence** applied to all repos (MPL-2.0 + NOTICE where needed).
- [ ] **DCO** adopted; CLA explicitly declined in writing.
- [ ] **Sponsorship agreement** — Forkable Ltd → Foundation, cash/staff time,
      publicly disclosed, no extra governance rights.
- [ ] **Service agreements** — market rate, conflict-free approval, AGM-reported.
- [ ] **Trademark policy** — set by Foundation bylaw, binds all members equally.
- [ ] **Membership classes & caps** — vote cap and committee-seat cap per
      organisation + related parties; aggregate cap on commercial members.

## Related-party rules (keeping the charity safe)

A charity may make profits only if they all go to its charitable purposes, never to
individuals or non-charitable organisations — including the company. The textbook
thing to avoid: directors setting up a charity so the company can borrow from it
below market rates (treated as a separate, non-charitable purpose).

Money **can** still move both ways: the Foundation can pay the company (or any
related party) for goods/services if the payment is reasonable, supports its
purposes, properly managed, and reported as a related-party transaction.

## Tax watch-item

As at late 2025, Inland Revenue dropped the proposal to tax charities' business
income and shifted focus to tightening charity tax rules, with targeted consultation
on **donor-controlled charities** (one controlled by a donor / their family /
associates — which could describe a charity run by the company's founders). Confirm
how that landed with an adviser before committing to charity status.

---

*Sources: Companies Office / Charities Services guidance, Incorporated Societies Act
2022, as summarised in the originating design session. Verify current rules and
timeframes with an NZ adviser before relying on them.*

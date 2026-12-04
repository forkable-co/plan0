# Deploying the forkable.co placeholder — Cloudflare Pages

The site is static (no build step). The publish root is this `site/` directory;
the only server-side code is **one Cloudflare Pages Function** that handles the
contact form (see "Contact form" below):

```
site/                      ← pages_build_output_dir (static assets)
  index.html
  assets/…
functions/                 ← Pages Functions (repo root, compiled by Pages)
  api/enquiry.js           → POST /api/enquiry
```

External dependency is Google Fonts (Figtree + Albert Sans) over HTTPS.
Deploy config lives in `../wrangler.toml` (`pages_build_output_dir = "site"`).
`functions/` sits at the repo root, beside `site/`, and Cloudflare Pages picks it
up automatically on deploy — no extra config.

## What you need

| Thing | Why | Who |
| --- | --- | --- |
| A **Cloudflare account** (free) | Hosts the Pages project + DNS | You create it |
| **Node.js** + `wrangler` CLI | Runs the deploy | Installed locally |
| `wrangler login` (browser auth) | Authorises the CLI to your account | You (one-time) |
| **Gandi login** | Switch nameservers to Cloudflare | You |

The deploy and all DNS/account steps need your logins, so you run them — this repo
provides the config and exact commands.

## 1. Local preview (fish)

```fish
cd /home/alex/projects/forkable/site
python3 -m http.server 8080
# open http://localhost:8080
```

## 2. Install wrangler + log in (one-time)

```fish
npm install -g wrangler
wrangler login            # opens a browser to authorise your Cloudflare account
```

## 3. Deploy

The `forkable` Pages project already exists (created once with `--force`, because
the current wrangler tries to steer new projects into Workers). Deploy the `site/`
folder to **production**:

```fish
./scripts/deploy.sh
```

That wraps `npx wrangler pages deploy --branch main --commit-dirty=true`. Live at:

- **Production: https://forkable-6wm.pages.dev**
- Each deploy also prints a unique `<hash>.forkable-6wm.pages.dev` preview URL.

`--branch main` is required: this repo's working branch is `feat/org-collateral`, and
a bare `wrangler pages deploy` would publish to a *preview* URL, not production.
Re-run the script after any edit to `site/`.

## 4. Point forkable.co at it (domain is on Gandi)

The apex domain can't use a CNAME, so let **Cloudflare run the DNS** while
registration stays at Gandi:

1. Cloudflare dashboard → **Domains** → **Onboard a domain**. Enter `forkable.co`,
   let the DNS quick-scan import your current Gandi records, **Continue**, then pick
   the **Free** plan.
2. Review the imported records, then Cloudflare shows your **two assigned
   nameservers** (e.g. `xxx.ns.cloudflare.com`). They're fixed — you can't choose
   them; you can find them again later on the zone **Overview** page.
3. In **Gandi** → the domain → **Nameservers**: first **turn off DNSSEC** if it's on
   (otherwise resolution breaks), then replace Gandi's nameservers with Cloudflare's
   two — **copied exactly**. Registration and ownership stay at Gandi; only DNS
   hosting moves. Reversible.
4. Wait for activation — usually minutes, up to ~24h. The domain shows **Active** on
   the Domains page and Cloudflare emails you.
5. Cloudflare → **Workers & Pages** → `forkable` project → **Custom domains** →
   **Set up a domain** → enter `forkable.co`, **Continue**; repeat for
   `www.forkable.co`. Now that DNS is on Cloudflare it creates the CNAME and issues
   the HTTPS certs for you automatically.

## 5. Contact form (all Cloudflare, free, no mailbox)

The enquiry form on the page POSTs to the `functions/api/enquiry.js` Pages Function,
which sends each message as email via **Cloudflare Email Service**. You do **not**
need a mailbox or mailserver on `forkable.co` — enquiries are delivered to an inbox
you already own (e.g. your personal address). On the **Workers Free** plan, sending
to a *verified* destination address is free and doesn't count against any quota.

Until this is set up the form still works: it falls back to opening the visitor's
email app via `mailto:` (and the static artifact preview always uses that fallback,
since it has no Function).

**One-time setup — all in the Cloudflare dashboard (DNS already on Cloudflare):**

1. **Receive mail at `hello@forkable.co`** (also fixes the `mailto:` links, which
   bounce until this exists) — **Email** → **Email Routing**:
   - **Onboard** `forkable.co` (adds MX + SPF + DKIM automatically; existing
     non-Cloudflare MX records block onboarding).
   - **Destination addresses** → add `alex@robot5x.com` → click **Verify** in the
     email Cloudflare sends. *(This verified address is also what makes form sends
     free on the Free plan.)*
   - **Routing rules** → custom address `hello` → **Send to** `alex@robot5x.com`.
2. **Let the domain send** — **Compute (Workers)** → **Email Service** →
   **Email Sending** → **Onboard domain** `forkable.co` (adds the `cf-bounce.*`
   DNS records automatically; ~5–15 min to verify).
3. **API token** — **My Profile** → **API Tokens** → **Create Token** →
   **Create Custom Token** → **Get started**. Add one permission row:
   **Account** · **Email Sending** · **Edit** (Cloudflare docs name it
   "Email Sending: Edit"). **Account Resources** → Include → your account.
   Continue → **Create Token** → copy the secret (shown once).
   *Note: the `Email Sending` permission only appears in the dropdown after
   step 2 (the account must be onboarded/entitled for Email Sending).*
4. **Set the Function's config.** The secret goes in the dashboard; the three
   non-secret vars live in `../wrangler.toml` under `[vars]`.

   > **Why the split:** a `wrangler pages deploy` treats `wrangler.toml` as the
   > source of truth for plain-text vars and **wipes any set in the dashboard**
   > on every deploy. Secrets are exempt. So Text vars set only in the dashboard
   > silently vanish — put them in `wrangler.toml` instead.

   | Name | Value | Where |
   | --- | --- | --- |
   | `CF_EMAIL_TOKEN` | the token from step 3 | Pages → Settings → **Variables and secrets**, type **Secret** |
   | `CF_ACCOUNT_ID` | account id (`wrangler whoami`) | `wrangler.toml` `[vars]` |
   | `ENQUIRY_FROM` | e.g. `enquiries@forkable.co` (on the onboarded domain) | `wrangler.toml` `[vars]` |
   | `ENQUIRY_TO` | the verified destination from step 1 | `wrangler.toml` `[vars]` |

5. **Re-deploy** (`./scripts/deploy.sh`) so the Function picks up the vars, then
   submit a test enquiry from the live site and confirm it lands in your inbox.

If any var is missing the Function returns a clean error and the form falls back to
`mailto:`, so a half-finished setup never looks broken to a visitor.

## Notes

- **No git remote required** — this is direct-upload deploy. Add a git-connected
  Pages project later only if you want auto-publish on push.
- **Fonts:** currently Google Fonts CDN. To drop the third-party request later,
  self-host the two woff2 files under `assets/` and swap the `<link>` for a local
  `@font-face`. Brand face is Figtree (see `../brand/type.md`).

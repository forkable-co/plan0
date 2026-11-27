# Deploying the forkable.co placeholder — Cloudflare Pages

The site is **fully static** — no build step, no backend. The publish root is this
`site/` directory:

```
site/
  index.html
  assets/forkable-app-icon.svg
```

Only external dependency is Google Fonts (Figtree + JetBrains Mono) over HTTPS.
Deploy config lives in `../wrangler.toml` (`pages_build_output_dir = "site"`).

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

## Notes

- **No git remote required** — this is direct-upload deploy. Add a git-connected
  Pages project later only if you want auto-publish on push.
- **Fonts:** currently Google Fonts CDN. To drop the third-party request later,
  self-host the two woff2 files under `assets/` and swap the `<link>` for a local
  `@font-face`. Brand face is Figtree (see `../brand/type.md`).

#!/usr/bin/env sh
# Deploy the forkable.co placeholder site to Cloudflare Pages (production).
# Usage: ./scripts/deploy.sh   (run from anywhere; cd's to repo root)
set -eu
cd "$(dirname "$0")/.."
exec npx wrangler pages deploy --branch main --commit-dirty=true "$@"

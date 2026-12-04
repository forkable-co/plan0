// POST /api/enquiry — Forkable contact form handler (Cloudflare Pages Function).
//
// Sends each enquiry as an email via the Cloudflare Email Service REST API.
// No third-party provider, no mailbox on the domain required: the message is
// delivered to a Cloudflare Email Routing *destination address* you already own
// (e.g. a personal inbox). On the Workers Free plan, sends to a *verified*
// destination are free and do not count against any quota.
//
// Required Pages env vars (Settings → Environment variables / Secrets):
//   CF_ACCOUNT_ID   your Cloudflare account id
//   CF_EMAIL_TOKEN  API token with the Email Sending permission  (mark as Secret)
//   ENQUIRY_FROM    a from-address on the onboarded sending domain, e.g. enquiries@forkable.co
//   ENQUIRY_TO      the verified destination inbox that receives enquiries
//
// See site/DEPLOY.md for the one-time Cloudflare setup.

const MAX = { name: 120, org: 160, email: 254, msg: 4000 };

const json = (status, body) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json; charset=utf-8" },
  });

const clean = (v, max) => (typeof v === "string" ? v.trim().slice(0, max) : "");
// Pragmatic email check — not RFC-perfect, just rejects obvious junk.
const looksLikeEmail = (v) => /^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(v);

export async function onRequestPost(context) {
  const { request, env } = context;

  let data;
  try {
    const ct = request.headers.get("content-type") || "";
    if (ct.includes("application/json")) {
      data = await request.json();
    } else {
      const form = await request.formData();
      data = Object.fromEntries(form.entries());
    }
  } catch {
    return json(400, { ok: false, error: "Could not read the form." });
  }

  // Honeypot: real people leave this empty; bots fill it. Pretend success.
  if (clean(data.company_website, 200)) return json(200, { ok: true });

  const name = clean(data.name, MAX.name);
  const org = clean(data.org, MAX.org);
  const email = clean(data.email, MAX.email);
  const msg = clean(data.msg, MAX.msg);

  if (!looksLikeEmail(email)) {
    return json(400, { ok: false, error: "Please enter a valid email address." });
  }

  const missing = [];
  for (const k of ["CF_ACCOUNT_ID", "CF_EMAIL_TOKEN", "ENQUIRY_FROM", "ENQUIRY_TO"]) {
    if (!env[k]) missing.push(k);
  }
  if (missing.length) {
    return json(500, { ok: false, error: "Enquiry form is not configured yet." });
  }

  const subject =
    "Forkable enquiry" + (org ? ` — ${org}` : name ? ` — ${name}` : "");
  const text = [
    name ? `Name: ${name}` : null,
    org ? `Organisation: ${org}` : null,
    `Email: ${email}`,
    "",
    msg || "(no message)",
    "",
    "— sent from the forkable.co enquiry form",
  ]
    .filter((l) => l !== null)
    .join("\n");

  const payload = {
    from: env.ENQUIRY_FROM,
    to: env.ENQUIRY_TO,
    reply_to: email,
    subject: subject.slice(0, 998),
    text,
  };

  let res;
  try {
    res = await fetch(
      `https://api.cloudflare.com/client/v4/accounts/${env.CF_ACCOUNT_ID}/email/sending/send`,
      {
        method: "POST",
        headers: {
          authorization: `Bearer ${env.CF_EMAIL_TOKEN}`,
          "content-type": "application/json",
        },
        body: JSON.stringify(payload),
      }
    );
  } catch {
    return json(502, { ok: false, error: "Could not reach the mail service." });
  }

  if (!res.ok) {
    // Log server-side for debugging; don't leak details to the visitor.
    let detail = "";
    try {
      detail = JSON.stringify(await res.json());
    } catch {
      detail = await res.text();
    }
    console.error("Email Service send failed", res.status, detail);
    return json(502, { ok: false, error: "Sorry — sending failed. Please email us directly." });
  }

  return json(200, { ok: true });
}

// Anything other than POST → 405.
export async function onRequest(context) {
  if (context.request.method === "POST") return onRequestPost(context);
  return new Response("Method Not Allowed", {
    status: 405,
    headers: { allow: "POST" },
  });
}

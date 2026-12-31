import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { api } from "./api/client";
import type { components } from "./api/schema";
import { Icon } from "./icons";
import { useToast } from "./toast";
import { PageEditor } from "./editor";
import { Board, SpaceOverview } from "./board";
import { RoadmapView } from "./roadmap";
import { msg, initialsOf } from "./util";
import { t, LocalePicker } from "./i18n";
import { Select } from "./ui";
import { SuiteHeader, type SuiteApp } from "@forkable-co/ui";

type Space = components["schemas"]["Space"];
type Page = components["schemas"]["Page"];
type Auth = components["schemas"]["AuthResponse"];
type Member = components["schemas"]["Member"];
type GrantRow = components["schemas"]["GrantRow"];
type Comment = components["schemas"]["Comment"];
type Attachment = components["schemas"]["Attachment"];
type EmailSettings = components["schemas"]["EmailSettings"];
type SearchResult = components["schemas"]["SearchResult"];
type Group = components["schemas"]["Group"];
type GroupMember = components["schemas"]["GroupMember"];
type Invitation = components["schemas"]["Invitation"];
type InviteLookup = components["schemas"]["InviteLookup"];
type TemplateInfo = components["schemas"]["TemplateInfo"];
type TokenInfo = components["schemas"]["TokenInfo"];

/// Token from an /invite/<token> link, if we're on one.
function inviteTokenFromUrl(): string | null {
  const m = window.location.pathname.match(/^\/invite\/([^/]+)/);
  return m ? decodeURIComponent(m[1]) : null;
}

/** The suite products this deployment can reach, for the launcher. plan0's SPA is
 *  served at the root, so its own entry is "/". An umbrella/suite deploy populates
 *  the siblings from id0 entitlements (a follow-up — see the platform identity docs). */
const APPS: SuiteApp[] = [{ key: "plan0", name: "plan0", href: "/" }];

// plan0's wordmark for the suite strip: the branch house-mark badge + the product
// name — the same brand treatment plan0 uses on its sign-in screen and sidebar.
function Wordmark() {
  return (
    <span className="suite-wordmark">
      <span className="brand-mark">
        <Icon name="branch" size={15} />
      </span>{" "}
      plan0 {/* i18n-ignore: brand wordmark */}
    </span>
  );
}

export function App() {
  const [me, setMe] = useState<Auth | null>(null);
  const [loading, setLoading] = useState(true);
  const [inviteToken, setInviteToken] = useState<string | null>(
    inviteTokenFromUrl(),
  );

  useEffect(() => {
    api.GET("/v1/auth/me").then(({ data }) => {
      if (data) setMe(data);
      setLoading(false);
    });
  }, []);

  function clearInviteUrl() {
    window.history.replaceState(null, "", "/");
    setInviteToken(null);
  }

  if (loading)
    return (
      <div className="auth-screen">
        <div className="muted">{t("Loading…")}</div>
      </div>
    );
  if (inviteToken)
    return (
      <AcceptInvite
        token={inviteToken}
        onAccepted={(a) => {
          setMe(a);
          clearInviteUrl();
        }}
        onDismiss={clearInviteUrl}
      />
    );
  if (me) return <Workspace me={me} onLogout={() => setMe(null)} />;
  return <AuthScreen onAuthed={setMe} />;
}

function AuthShell({ children }: { children: ReactNode }) {
  return (
    <div className="auth-screen">
      <div className="auth-box">
        <div className="auth-brand">
          <span className="brand-mark">
            <Icon name="branch" size={17} />
          </span>{" "}
          plan0 {/* i18n-ignore: brand wordmark */}
        </div>
        <div className="auth-tag">
          {t("Planning & collaboration for mission-driven teams")}
        </div>
        {children}
      </div>
    </div>
  );
}

function AcceptInvite({
  token,
  onAccepted,
  onDismiss,
}: {
  token: string;
  onAccepted: (a: Auth) => void;
  onDismiss: () => void;
}) {
  const [info, setInfo] = useState<InviteLookup | null>(null);
  const [gone, setGone] = useState(false);
  const [displayName, setDisplayName] = useState("");
  const [password, setPassword] = useState("");
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    api
      .GET("/v1/invitations/lookup", { params: { query: { token } } })
      .then(({ data }) => (data ? setInfo(data) : setGone(true)));
  }, [token]);

  async function accept(e: FormEvent) {
    e.preventDefault();
    setErr(null);
    const { data, error } = await api.POST("/v1/invitations/accept", {
      body: { token, display_name: displayName || null, password },
    });
    if (data) onAccepted(data);
    else setErr(msg(error));
  }

  if (gone) {
    return (
      <AuthShell>
        <div className="card">
          <h2>{t("Invitation unavailable")}</h2>
          <p className="muted">
            {t("This invitation link is invalid, expired, or already used.")}
          </p>
          <button className="ghost" onClick={onDismiss}>
            {t("Continue")}
          </button>
        </div>
      </AuthShell>
    );
  }
  if (!info)
    return (
      <AuthShell>
        <div className="card">{t("Loading invitation…")}</div>
      </AuthShell>
    );

  return (
    <AuthShell>
      <form onSubmit={accept} className="card">
      <h2>{t("Join {org}", { org: info.org_name })}</h2>
      <p className="muted">
        {t("Invited as")} <strong>{info.role}</strong> · {info.email}
      </p>
      {info.needs_account && (
        <>
          <label>{t("Your name")}</label>
          <input
            value={displayName}
            onChange={(e) => setDisplayName(e.target.value)}
          />
        </>
      )}
      <label>{info.needs_account ? t("Create a password") : t("Your password")}</label>
      <input
        type="password"
        value={password}
        onChange={(e) => setPassword(e.target.value)}
      />
      <button type="submit">
        {info.needs_account ? t("Create account & join") : t("Join")}
      </button>{" "}
      <button type="button" className="ghost" onClick={onDismiss}>
        {t("Cancel")}
      </button>
        {err && <div className="err">{err}</div>}
      </form>
    </AuthShell>
  );
}

function AuthScreen({ onAuthed }: { onAuthed: (a: Auth) => void }) {
  const [mode, setMode] = useState<"login" | "signup">("login");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [orgName, setOrgName] = useState("");
  const [err, setErr] = useState<string | null>(null);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setErr(null);
    if (mode === "login") {
      const { data, error } = await api.POST("/v1/auth/login", {
        body: { email, password },
      });
      if (data) onAuthed(data);
      else setErr(msg(error));
    } else {
      const { data, error } = await api.POST("/v1/auth/signup", {
        body: { email, password, display_name: displayName, org_name: orgName },
      });
      if (data) onAuthed(data);
      else setErr(msg(error));
    }
  }

  return (
    <AuthShell>
      <div className="card">
        <h2>{mode === "login" ? t("Welcome back") : t("Create your organisation")}</h2>
        <p className="muted" style={{ marginTop: 4, marginBottom: 4 }}>
          {mode === "login"
            ? t("Log in to your workspace.")
            : t("Set up a workspace for your team in seconds.")}
        </p>
        <form onSubmit={submit}>
        {mode === "signup" && (
          <>
            <label>{t("Org name")}</label>
            <input value={orgName} onChange={(e) => setOrgName(e.target.value)} />
            <label>{t("Your name")}</label>
            <input value={displayName} onChange={(e) => setDisplayName(e.target.value)} />
          </>
        )}
        <label>{t("Email")}</label>
        <input type="email" value={email} onChange={(e) => setEmail(e.target.value)} />
        <label>{t("Password")}</label>
        <input
          type="password"
          value={password}
          onChange={(e) => setPassword(e.target.value)}
        />
        <button type="submit" className="btn-block" style={{ marginTop: 16 }}>
          {mode === "login" ? t("Log in") : t("Create workspace")}
        </button>
        {err && <div className="err">{err}</div>}
        <div className="auth-switch">
          {mode === "login" ? t("New to plan0?") : t("Already have an account?")}{" "}
          <button
            type="button"
            className="linklike"
            onClick={() => setMode(mode === "login" ? "signup" : "login")}
          >
            {mode === "login" ? t("Create an organisation") : t("Log in")}
          </button>
        </div>
        </form>
      </div>
    </AuthShell>
  );
}

function Workspace({ me, onLogout }: { me: Auth; onLogout: () => void }) {
  const toast = useToast();
  const [spaces, setSpaces] = useState<Space[]>([]);
  const [templates, setTemplates] = useState<TemplateInfo[]>([]);
  const [selected, setSelected] = useState<Space | null>(null);
  const [slug, setSlug] = useState("");
  const [name, setName] = useState("");
  const [err, setErr] = useState<string | null>(null);

  async function loadSpaces() {
    const { data, error } = await api.GET("/v1/spaces");
    if (data) setSpaces(data);
    else setErr(msg(error));
  }
  useEffect(() => {
    loadSpaces();
    api.GET("/v1/space-templates").then(({ data }) => {
      if (data) setTemplates(data);
    });
  }, []);

  async function createFromTemplate(key: string) {
    setErr(null);
    const { data, error } = await api.POST("/v1/space-templates/{key}", {
      params: { path: { key } },
      body: {},
    });
    if (error) {
      setErr(msg(error));
      toast(msg(error), "error");
    } else {
      await loadSpaces();
      if (data) {
        setSelected(data);
        toast(t("Created “{name}”", { name: data.name }));
      }
    }
  }

  async function createSpace(e: FormEvent) {
    e.preventDefault();
    setErr(null);
    const { error } = await api.POST("/v1/spaces", {
      body: { slug, name, is_private: false },
    });
    if (error) {
      setErr(msg(error));
      toast(msg(error), "error");
    } else {
      toast(t("Created “{name}”", { name }));
      setSlug("");
      setName("");
      loadSpaces();
    }
  }

  async function deleteSpace(id: string) {
    const gone = spaces.find((s) => s.id === id);
    await api.DELETE("/v1/spaces/{space_id}", {
      params: { path: { space_id: id } },
    });
    if (gone) toast(t("Deleted “{name}”", { name: gone.name }), "info");
    loadSpaces();
  }

  const [view, setView] = useState<"home" | "settings" | "roadmap">("home");
  const [meName, setMeName] = useState("");
  const [meEmail, setMeEmail] = useState("");
  const [q, setQ] = useState("");
  const [results, setResults] = useState<SearchResult[]>([]);

  useEffect(() => {
    api.GET("/v1/members").then(({ data }) => {
      const m = data?.find((x) => x.user_id === me.user_id);
      if (m) {
        setMeName(m.display_name || m.email);
        setMeEmail(m.email);
      }
    });
  }, [me.user_id]);

  async function doSearch(e: FormEvent) {
    e.preventDefault();
    if (!q.trim()) {
      setResults([]);
      return;
    }
    const { data } = await api.GET("/v1/search", { params: { query: { q } } });
    setResults(data ?? []);
    setSelected(null);
    setView("home");
  }
  function openResult(r: SearchResult) {
    const sp = spaces.find((s) => s.id === r.space_id);
    if (sp) setSelected(sp);
  }

  async function logout() {
    await fetch("/v1/auth/logout", { method: "POST", credentials: "include" });
    onLogout();
  }

  function openSpace(s: Space) {
    setSelected(s);
    setView("home");
    setResults([]);
  }

  // When the gateway loads plan0 in its iframe, the gateway already provides the
  // suite chrome — suppress our own SuiteHeader there to avoid a doubled shell
  // (matches the other suite apps). Standalone plan0 shows it.
  const embedded = typeof window !== "undefined" && window.self !== window.top;

  return (
    <div className={"app-shell" + (embedded ? " embedded" : "")}>
      {!embedded && (
        <SuiteHeader
          product=""
          brand={<Wordmark />}
          apps={APPS}
          current="plan0"
          user={{ name: meName || t("Signed in"), email: meEmail || undefined }}
          onSignOut={logout}
        />
      )}
      <div className="app">
      <aside className="sidebar">
        <button
          type="button"
          className={
            "side-item side-home" +
            (!selected && view === "home" ? " active" : "")
          }
          title={t("Go to all spaces")}
          onClick={() => {
            setSelected(null);
            setView("home");
          }}
        >
          <span className="side-item-ic">
            <Icon name="grid" size={15} />
          </span>
          <span className="side-item-tx">{t("All spaces")}</span>
        </button>
        <form className="side-search" onSubmit={doSearch}>
          <span className="srch-ic">
            <Icon name="search" size={15} />
          </span>
          <input
            placeholder={t("Search pages…")}
            value={q}
            onChange={(e) => setQ(e.target.value)}
          />
        </form>
        <nav className="side-nav">
          <button
            className={"side-item" + (view === "roadmap" ? " active" : "")}
            onClick={() => {
              setSelected(null);
              setView("roadmap");
            }}
          >
            <span className="side-item-ic">
              <Icon name="target" size={15} />
            </span>
            <span className="side-item-tx">{t("Roadmap")}</span>
          </button>
          <div className="side-label">{t("Spaces")}</div>
          {spaces.map((s) => (
            <button
              key={s.id}
              className={"side-item" + (selected?.id === s.id ? " active" : "")}
              onClick={() => openSpace(s)}
            >
              <span className="side-item-ic">
                <Icon name={s.is_private ? "lock" : "hash"} size={15} />
              </span>
              <span className="side-item-tx">{s.name}</span>
            </button>
          ))}
          {spaces.length === 0 && <div className="side-empty">{t("No spaces yet")}</div>}
          <button
            className="side-item side-new"
            onClick={() => {
              setSelected(null);
              setView("home");
            }}
          >
            <span className="side-item-ic">
              <Icon name="plus" size={15} />
            </span>
            <span className="side-item-tx">{t("New space")}</span>
          </button>
        </nav>
        <div className="side-foot">
          <button
            className={"side-item" + (view === "settings" ? " active" : "")}
            onClick={() => {
              setSelected(null);
              setView("settings");
            }}
          >
            <span className="side-item-ic">
              <Icon name="settings" size={15} />
            </span>
            <span className="side-item-tx">{t("Settings")}</span>
          </button>
          {/* Standalone only: the suite shell owns the account chrome + language setting. */}
          {!embedded && <LocalePicker className="side-locale" />}
          <div className="side-user">
            <div className="side-user-ava">{initialsOf(meName || "U")}</div>
            <div className="side-user-meta">
              <div className="side-user-name">{meName || t("Signed in")}</div>
              <div className="side-user-sub">
                {t("tenant {id}…", { id: me.tenant_id.slice(0, 8) })}
              </div>
            </div>
            <button className="btn-icon" title={t("Log out")} onClick={logout}>
              <Icon name="logout" size={16} />
            </button>
          </div>
        </div>
      </aside>

      <main className="main">
        {selected ? (
          <SpaceView
            space={selected}
            onBack={() => {
              setSelected(null);
              loadSpaces();
            }}
          />
        ) : view === "roadmap" ? (
          <>
            <div className="topbar">
              <span className="crumb">
                <b>{t("Roadmap")}</b>
              </span>
            </div>
            <RoadmapView
              onOpenSpace={(id) => {
                const s = spaces.find((sp) => sp.id === id);
                if (s) openSpace(s);
              }}
            />
          </>
        ) : view === "settings" ? (
          <>
            <div className="topbar">
              <span className="crumb">
                <b>{t("Settings")}</b>
              </span>
            </div>
            <div className="content">
              <div className="page-head">
                <h1>{t("Settings")}</h1>
                <div className="sub">
                  {t("Members, teams, access tokens, and organisation preferences.")}
                </div>
              </div>
              <MembersPanel />
              <GroupsPanel />
              <TokensPanel />
              <SettingsPanel />
            </div>
          </>
        ) : (
          <>
            <div className="topbar">
              <span className="crumb">
                <b>{t("Spaces")}</b>
              </span>
            </div>
            <div className="content">
              <SpacesHome
                spaces={spaces}
                templates={templates}
                results={results}
                onOpen={openSpace}
                onOpenResult={openResult}
                onDelete={deleteSpace}
                onCreate={createSpace}
                onTemplate={createFromTemplate}
                slug={slug}
                setSlug={setSlug}
                name={name}
                setName={setName}
                err={err}
              />
            </div>
          </>
        )}
      </main>
      </div>
    </div>
  );
}

function SpacesHome({
  spaces,
  templates,
  results,
  onOpen,
  onOpenResult,
  onDelete,
  onCreate,
  onTemplate,
  slug,
  setSlug,
  name,
  setName,
  err,
}: {
  spaces: Space[];
  templates: TemplateInfo[];
  results: SearchResult[];
  onOpen: (s: Space) => void;
  onOpenResult: (r: SearchResult) => void;
  onDelete: (id: string) => void;
  onCreate: (e: FormEvent) => void;
  onTemplate: (key: string) => void;
  slug: string;
  setSlug: (v: string) => void;
  name: string;
  setName: (v: string) => void;
  err: string | null;
}) {
  const [creating, setCreating] = useState(false);

  return (
    <div>
      <div className="page-head">
        <div className="title-row">
          <h1>{t("Spaces")}</h1>
          <div className="head-actions">
            <button onClick={() => setCreating((c) => !c)}>
              {creating ? (
                <>
                  <Icon name="close" size={15} /> {t("Close")}
                </>
              ) : (
                <>
                  <Icon name="plus" size={15} /> {t("New space")}
                </>
              )}
            </button>
          </div>
        </div>
        <div className="sub">
          {t("A space per team or initiative — each has a kanban board and shared documents.")}
        </div>
      </div>

      {results.length > 0 && (
        <div className="section">
          <div className="section-head">
            <h2>{t("Search results")}</h2>
            <span className="count">{results.length}</span>
          </div>
          <div className="card" style={{ padding: "6px 14px" }}>
            <ul>
              {results.map((r) => (
                <li key={r.page_id} onClick={() => onOpenResult(r)}>
                  <span>
                    <span className="list-ic">
                      <Icon name="file" size={15} />
                    </span>
                    {r.title}
                  </span>
                  <span className="muted">
                    {t("in")} {spaces.find((s) => s.id === r.space_id)?.name ?? t("a space")}
                  </span>
                </li>
              ))}
            </ul>
          </div>
        </div>
      )}

      {creating && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2>{t("Create a space")}</h2>
          {templates.length > 0 && (
            <>
              <p className="muted">
                {t("Start from a template — it seeds starter pages for you:")}
              </p>
              <div className="tpl-list">
                {templates.map((t) => (
                  <button
                    key={t.key}
                    className="tpl"
                    onClick={() => onTemplate(t.key)}
                  >
                    <span className="tpl-ic">
                      <Icon name={t.is_private ? "lock" : "clipboard"} size={17} />
                    </span>
                    <span>
                      <span className="tpl-name">{t.name}</span>
                      <div className="tpl-desc">{t.description}</div>
                    </span>
                  </button>
                ))}
              </div>
              <p className="muted" style={{ marginTop: 14 }}>
                {t("…or start from blank:")}
              </p>
            </>
          )}
          <form onSubmit={onCreate}>
            <div className="row">
              <div>
                <label>{t("Name")}</label>
                <input
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder={t("e.g. Fundraising")}
                />
              </div>
              <div>
                <label>{t("Slug")}</label>
                <input
                  value={slug}
                  onChange={(e) => setSlug(e.target.value)}
                  placeholder={t("fundraising")}
                />
              </div>
              <button type="submit">{t("Create")}</button>
            </div>
          </form>
          {err && <div className="err">{err}</div>}
        </div>
      )}

      {spaces.length > 0 ? (
        <div className="space-grid">
          {spaces.map((s) => (
            <div key={s.id} className="space-card" onClick={() => onOpen(s)}>
              <div className="sc-top">
                <span className="sc-ic">
                  <Icon name={s.is_private ? "lock" : "hash"} size={17} />
                </span>
                <button
                  className="chip-x sc-del"
                  title={t("Delete space")}
                  onClick={(e) => {
                    e.stopPropagation();
                    onDelete(s.id);
                  }}
                >
                  <Icon name="trash" size={15} />
                </button>
              </div>
              <div>
                <div className="sc-name">{s.name}</div>
                <div className="sc-slug">/{s.slug}</div>
              </div>
            </div>
          ))}
          <button className="space-card add" onClick={() => setCreating(true)}>
            <Icon name="plus" size={16} /> {t("New space")}
          </button>
        </div>
      ) : (
        !creating && (
          <div className="empty">
            <div className="em-ic">
              <Icon name="grid" size={22} />
            </div>
            <div className="em-title">{t("No spaces yet")}</div>
            <div className="em-sub">
              {t("Create your first space to start a board and shared docs.")}
            </div>
            <div style={{ marginTop: 14 }}>
              <button onClick={() => setCreating(true)}>
                <Icon name="plus" size={15} /> {t("Create your first space")}
              </button>
            </div>
          </div>
        )
      )}
    </div>
  );
}

function MembersPanel() {
  const toast = useToast();
  const [members, setMembers] = useState<Member[]>([]);
  const [invites, setInvites] = useState<Invitation[]>([]);
  const [email, setEmail] = useState("");
  const [role, setRole] = useState<"member" | "admin">("member");
  const [inviteEmail, setInviteEmail] = useState("");
  const [inviteRole, setInviteRole] = useState<"member" | "admin">("member");
  const [err, setErr] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);

  async function load() {
    const { data, error } = await api.GET("/v1/members");
    if (data) setMembers(data);
    else setErr(msg(error));
    const inv = await api.GET("/v1/invitations");
    if (inv.data) setInvites(inv.data);
  }
  useEffect(() => {
    load();
  }, []);

  async function invite(e: FormEvent) {
    e.preventDefault();
    setErr(null);
    setNote(null);
    const { error } = await api.POST("/v1/invitations", {
      body: { email: inviteEmail, role: inviteRole },
    });
    if (error) {
      setErr(msg(error));
      toast(msg(error), "error");
    } else {
      setNote(t("Invitation sent to {email}.", { email: inviteEmail }));
      toast(t("Invitation sent to {email}", { email: inviteEmail }));
      setInviteEmail("");
      load();
    }
  }

  async function revokeInvite(id: string) {
    await api.DELETE("/v1/invitations/{invitation_id}", {
      params: { path: { invitation_id: id } },
    });
    load();
  }

  async function add(e: FormEvent) {
    e.preventDefault();
    setErr(null);
    const { error } = await api.POST("/v1/members", { body: { email, role } });
    if (error) {
      setErr(msg(error));
      toast(msg(error), "error");
    } else {
      toast(t("Added {email}", { email }));
      setEmail("");
      load();
    }
  }

  async function remove(userId: string) {
    await api.DELETE("/v1/members/{user_id}", {
      params: { path: { user_id: userId } },
    });
    load();
  }

  return (
    <div className="card">
      <h2>
        <span className="h2-ic">
          <Icon name="users" size={16} />
        </span>
        {t("Members")}
      </h2>
      <ul>
        {members.map((m) => (
          <li key={m.user_id} style={{ cursor: "default" }}>
            <span>
              {m.display_name}{" "}
              <span className="muted">
                {m.email} · <span className="pill">{m.role}</span>
              </span>
            </span>
            <button className="ghost" onClick={() => remove(m.user_id)}>
              {t("remove")}
            </button>
          </li>
        ))}
      </ul>
      <form onSubmit={add} className="row">
        <div>
          <label>{t("Add member by email")}</label>
          <input type="email" value={email} onChange={(e) => setEmail(e.target.value)} />
        </div>
        <div>
          <label>{t("Role")}</label>
          <Select
            value={role}
            ariaLabel={t("Role")}
            onChange={(v) => setRole(v as "member" | "admin")}
            options={[
              { value: "member", label: t("member") },
              { value: "admin", label: t("admin") },
            ]}
          />
        </div>
        <button type="submit">{t("Add")}</button>
      </form>

      <h2>
        <span className="h2-ic">
          <Icon name="mail" size={16} />
        </span>
        {t("Invitations")}
      </h2>
      <p className="muted">
        {t("Invite someone who doesn't have an account yet — they'll get an email with a link to join.")}
      </p>
      <ul>
        {invites
          .filter((i) => !i.accepted)
          .map((i) => (
            <li key={i.id} style={{ cursor: "default" }}>
              <span>
                {i.email}{" "}
                <span className="muted">
                  · <span className="pill">{i.role}</span> · {t("pending")}
                </span>
              </span>
              <button className="ghost" onClick={() => revokeInvite(i.id)}>
                {t("revoke")}
              </button>
            </li>
          ))}
        {invites.filter((i) => !i.accepted).length === 0 && (
          <li className="muted">{t("No pending invitations.")}</li>
        )}
      </ul>
      <form onSubmit={invite} className="row">
        <div>
          <label>{t("Invite by email")}</label>
          <input
            type="email"
            value={inviteEmail}
            onChange={(e) => setInviteEmail(e.target.value)}
          />
        </div>
        <div>
          <label>{t("Role")}</label>
          <Select
            value={inviteRole}
            ariaLabel={t("Role")}
            onChange={(v) => setInviteRole(v as "member" | "admin")}
            options={[
              { value: "member", label: t("member") },
              { value: "admin", label: t("admin") },
            ]}
          />
        </div>
        <button type="submit">{t("Send invite")}</button>
      </form>
      {note && <div className="note">{note}</div>}
      {err && <div className="err">{err}</div>}
    </div>
  );
}

function SpaceView({ space, onBack }: { space: Space; onBack: () => void }) {
  const toast = useToast();
  const [pages, setPages] = useState<Page[]>([]);
  const [selected, setSelected] = useState<Page | null>(null);
  const [title, setTitle] = useState("");
  const [addingPage, setAddingPage] = useState(false);
  const [isPrivate, setIsPrivate] = useState(space.is_private);
  const [err, setErr] = useState<string | null>(null);
  // null = the space overview; an object = the board (optionally pre-filtered).
  const [boardMode, setBoardMode] = useState<{
    epic?: string;
    sprint?: string;
  } | null>(null);

  async function togglePrivacy() {
    const { data, error } = await api.PUT("/v1/spaces/{space_id}/privacy", {
      params: { path: { space_id: space.id } },
      body: { is_private: !isPrivate },
    });
    if (error) setErr(msg(error));
    else if (data) {
      setIsPrivate(data.is_private);
      toast(data.is_private ? t("Space is now restricted") : t("Space is now open"));
    }
  }

  async function loadPages() {
    const { data, error } = await api.GET("/v1/spaces/{space_id}/pages", {
      params: { path: { space_id: space.id } },
    });
    if (data) setPages(data);
    else setErr(msg(error));
  }
  useEffect(() => {
    loadPages();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [space.id]);

  async function createPage(e: FormEvent) {
    e.preventDefault();
    setErr(null);
    const { data, error } = await api.POST("/v1/spaces/{space_id}/pages", {
      params: { path: { space_id: space.id } },
      body: { title, body: "" },
    });
    if (error) {
      setErr(msg(error));
      toast(msg(error), "error");
    } else {
      setTitle("");
      await loadPages();
      if (data) {
        toast(t("Created “{title}”", { title: data.title }));
        setSelected(data);
      }
    }
  }

  if (selected) {
    return (
      <PageDetail
        page={selected}
        onBack={() => {
          setSelected(null);
          loadPages();
        }}
        onUpdated={(p) => setSelected(p)}
      />
    );
  }

  if (boardMode) {
    return (
      <>
        <div className="topbar">
          <button
            className="btn-icon"
            onClick={() => setBoardMode(null)}
            title={t("Back to space overview")}
          >
            <Icon name="back" size={16} />
          </button>
          <span className="crumb">
            <span style={{ cursor: "pointer" }} onClick={onBack}>
              {t("Spaces")}
            </span>
            <span className="sep">
              <Icon name="chevronRight" size={14} />
            </span>
            <span style={{ cursor: "pointer" }} onClick={() => setBoardMode(null)}>
              {space.name}
            </span>
            <span className="sep">
              <Icon name="chevronRight" size={14} />
            </span>
            <b>{t("Board")}</b>
          </span>
        </div>
        <div className="content wide">
          <Board
            spaceId={space.id}
            initialEpic={boardMode.epic}
            initialSprint={boardMode.sprint}
          />
        </div>
      </>
    );
  }

  return (
    <>
      <div className="topbar">
        <button className="btn-icon" onClick={onBack} title={t("Back to spaces")}>
          <Icon name="back" size={16} />
        </button>
        <span className="crumb">
          <span style={{ cursor: "pointer" }} onClick={onBack}>
            {t("Spaces")}
          </span>
          <span className="sep">
            <Icon name="chevronRight" size={14} />
          </span>
          <b>{space.name}</b>
        </span>
      </div>
      <div className="content wide">
        <div className="page-head">
          <div className="title-row">
            <h1>{space.name}</h1>
            <span className={"badge" + (isPrivate ? " lock" : "")}>
              <Icon name={isPrivate ? "lock" : "globe"} size={12} />
              {isPrivate ? t("Restricted") : t("Open")}
            </span>
            <div className="head-actions">
              <button onClick={() => setBoardMode({})}>
                <Icon name="grid" size={15} /> {t("Open board")}
              </button>
              <button className="ghost" onClick={togglePrivacy}>
                <Icon name={isPrivate ? "unlock" : "lock"} size={15} />
                {isPrivate ? t("Make open") : t("Make restricted")}
              </button>
            </div>
          </div>
          <div className="sub">
            {isPrivate
              ? t("Only org admins and invited people can see this space.")
              : t("Open to everyone in your organisation.")}
          </div>
        </div>

        <SpaceOverview spaceId={space.id} onOpenBoard={(f) => setBoardMode(f)} />

        <div className="section">
          <div className="section-head">
            <h2>{t("Pages")}</h2>
            <span className="count">{pages.length}</span>
            <div className="head-actions">
              <button
                className="ghost"
                onClick={() => setAddingPage((v) => !v)}
              >
                {addingPage ? (
                  <>
                    <Icon name="close" size={15} /> {t("Close")}
                  </>
                ) : (
                  <>
                    <Icon name="plus" size={15} /> {t("New page")}
                  </>
                )}
              </button>
            </div>
          </div>
          {addingPage && (
            <form onSubmit={createPage} className="card" style={{ marginBottom: 12 }}>
              <label>{t("Page title")}</label>
              <div className="row">
                <div>
                  <input
                    value={title}
                    onChange={(e) => setTitle(e.target.value)}
                    placeholder={t("e.g. Q1 plan")}
                    autoFocus
                  />
                </div>
                <button type="submit">{t("Create page")}</button>
              </div>
              {err && <div className="err">{err}</div>}
            </form>
          )}
          {pages.length > 0 ? (
            <div className="card" style={{ padding: "6px 14px" }}>
              <ul>
                {pages.map((p) => (
                  <li key={p.id} onClick={() => setSelected(p)}>
                    <span>
                      <span className="list-ic">
                        <Icon name={p.is_private ? "lock" : "file"} size={15} />
                      </span>
                      {p.title}
                    </span>
                    <Icon name="chevronRight" size={15} className="row-go" />
                  </li>
                ))}
              </ul>
            </div>
          ) : (
            !addingPage && (
              <div className="empty">
                <div className="em-ic">
                  <Icon name="file" size={22} />
                </div>
                <div className="em-title">{t("No pages yet")}</div>
                <div className="em-sub">
                  {t("Pages are shared documents — notes, plans, proposals.")}
                </div>
                <div style={{ marginTop: 14 }}>
                  <button onClick={() => setAddingPage(true)}>
                    <Icon name="plus" size={15} /> {t("Create a page")}
                  </button>
                </div>
              </div>
            )
          )}
        </div>

        <div className="section">
          <SharePanel objectType="space" objectId={space.id} />
        </div>
      </div>
    </>
  );
}

function PageDetail({
  page,
  onBack,
  onUpdated,
}: {
  page: Page;
  onBack: () => void;
  onUpdated: (p: Page) => void;
}) {
  const toast = useToast();
  const [editing, setEditing] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  async function save(markdown: string) {
    setErr(null);
    const { data, error } = await api.PUT("/v1/pages/{page_id}", {
      params: { path: { page_id: page.id } },
      body: { title: page.title, body: markdown },
    });
    if (error) {
      setErr(msg(error));
      return;
    }
    if (data) {
      onUpdated(data);
      setEditing(false);
      toast(t("Page saved"));
    }
  }

  async function del() {
    await api.DELETE("/v1/pages/{page_id}", {
      params: { path: { page_id: page.id } },
    });
    toast(t("Deleted “{title}”", { title: page.title }), "info");
    onBack();
  }

  async function togglePrivacy() {
    setErr(null);
    const { data, error } = await api.PUT("/v1/pages/{page_id}/privacy", {
      params: { path: { page_id: page.id } },
      body: { is_private: !page.is_private },
    });
    if (error) setErr(msg(error));
    else if (data) {
      onUpdated(data);
      toast(data.is_private ? t("Page is now private") : t("Page is now public"));
    }
  }

  return (
    <>
      <div className="topbar">
        <button className="btn-icon" onClick={onBack} title={t("Back to pages")}>
          <Icon name="back" size={16} />
        </button>
        <span className="crumb">
          <span style={{ cursor: "pointer" }} onClick={onBack}>
            {t("Pages")}
          </span>
          <span className="sep">
            <Icon name="chevronRight" size={14} />
          </span>
          <b>{page.title}</b>
        </span>
      </div>
      <div className="content">
        <div className="page-head">
          <div className="title-row">
            <h1>{page.title}</h1>
            {page.is_private && (
              <span className="badge lock">
                <Icon name="lock" size={12} />
                {t("Private")}
              </span>
            )}
            {!editing && (
              <div className="head-actions">
                <button onClick={() => setEditing(true)}>
                  <Icon name="edit" size={15} /> {t("Edit")}
                </button>
                <button className="ghost" onClick={togglePrivacy}>
                  <Icon name={page.is_private ? "unlock" : "lock"} size={15} />
                  {page.is_private ? t("Make public") : t("Make private")}
                </button>
                <button className="ghost" onClick={del}>
                  <Icon name="trash" size={15} /> {t("Delete")}
                </button>
              </div>
            )}
          </div>
          {page.is_private && (
            <div className="sub">
              {t("Only people granted access and space managers can see this page.")}
            </div>
          )}
        </div>

        {editing ? (
          <PageEditor
            pageId={page.id}
            initial={page.body}
            onSave={save}
            onCancel={() => setEditing(false)}
          />
        ) : (
          <div className="prose card">
            <ReactMarkdown remarkPlugins={[remarkGfm]}>
              {page.body || t("_This page is empty._")}
            </ReactMarkdown>
          </div>
        )}
        {!editing && (
          <div className="section">
            <Attachments pageId={page.id} />
          </div>
        )}
        {!editing && (
          <div className="section">
            <Comments pageId={page.id} />
          </div>
        )}
        {!editing && (
          <div className="section">
            <SharePanel objectType="page" objectId={page.id} />
          </div>
        )}
        {err && <div className="err">{err}</div>}
      </div>
    </>
  );
}

function SharePanel({
  objectType,
  objectId,
}: {
  objectType: "space" | "page";
  objectId: string;
}) {
  const [members, setMembers] = useState<Member[]>([]);
  const [groups, setGroups] = useState<Group[]>([]);
  const [grants, setGrants] = useState<GrantRow[]>([]);
  const [kind, setKind] = useState<"user" | "group">("user");
  const [subjectId, setSubjectId] = useState("");
  const [relation, setRelation] = useState("viewer");
  const [visible, setVisible] = useState(true);
  const [err, setErr] = useState<string | null>(null);

  const relations =
    objectType === "space" ? ["viewer", "editor", "owner"] : ["viewer", "editor"];

  async function load() {
    const m = await api.GET("/v1/members");
    if (m.data) setMembers(m.data);
    const gr = await api.GET("/v1/groups");
    if (gr.data) setGroups(gr.data);
    const g = await api.GET("/v1/grants", {
      params: { query: { object_type: objectType, object_id: objectId } },
    });
    if (g.data) setGrants(g.data);
    else setVisible(false); // not a manager of this object
  }
  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [objectId]);

  if (!visible) return null;

  const labelOf = (g: GrantRow) =>
    g.subject_type === "group"
      ? `${groups.find((x) => x.id === g.subject_id)?.name ?? "group"} (team)`
      : (members.find((m) => m.user_id === g.subject_id)?.email ??
        `${g.subject_id.slice(0, 8)}…`);

  async function add(e: FormEvent) {
    e.preventDefault();
    setErr(null);
    if (!subjectId) return;
    const { error } = await api.POST("/v1/grants", {
      body: {
        object_type: objectType,
        object_id: objectId,
        relation,
        subject_id: subjectId,
        subject_type: kind,
      },
    });
    if (error) setErr(msg(error));
    else load();
  }
  async function revoke(g: GrantRow) {
    await api.DELETE("/v1/grants", {
      params: {
        query: {
          object_type: objectType,
          object_id: objectId,
          relation: g.relation,
          subject_id: g.subject_id,
          subject_type: g.subject_type,
        },
      },
    });
    load();
  }

  const shareable = grants.filter(
    (g) => g.subject_type === "user" || g.subject_type === "group",
  );

  return (
    <div className="card">
      <h2>
        <span className="h2-ic">
          <Icon name="share" size={16} />
        </span>
        {t("Share")}
      </h2>
      <ul>
        {shareable.map((g, i) => (
          <li key={i} style={{ cursor: "default" }}>
            <span className="muted">
              {labelOf(g)} · {g.relation}
            </span>{" "}
            <button className="ghost" onClick={() => revoke(g)}>
              {t("revoke")}
            </button>
          </li>
        ))}
        {shareable.length === 0 && <li className="muted">{t("No grants.")}</li>}
      </ul>
      <form onSubmit={add} className="row">
        <div>
          <label>{t("Type")}</label>
          <Select
            value={kind}
            ariaLabel={t("Type")}
            onChange={(v) => {
              setKind(v as "user" | "group");
              setSubjectId("");
            }}
            options={[
              { value: "user", label: t("Person") },
              { value: "group", label: t("Team") },
            ]}
          />
        </div>
        <div>
          <label>{kind === "user" ? t("Person") : t("Team")}</label>
          <Select
            value={subjectId}
            placeholder={t("Select…")}
            ariaLabel={kind === "user" ? t("Person") : t("Team")}
            onChange={setSubjectId}
            options={
              kind === "user"
                ? members.map((m) => ({ value: m.user_id, label: m.email }))
                : groups.map((gr) => ({ value: gr.id, label: gr.name }))
            }
          />
        </div>
        <div>
          <label>{t("Access")}</label>
          <Select
            value={relation}
            ariaLabel={t("Access")}
            onChange={setRelation}
            options={relations.map((r) => ({ value: r, label: r }))}
          />
        </div>
        <button type="submit">{t("Grant")}</button>
      </form>
      {err && <div className="err">{err}</div>}
    </div>
  );
}

function TokensPanel() {
  const toast = useToast();
  const [tokens, setTokens] = useState<TokenInfo[]>([]);
  const [name, setName] = useState("");
  const [fresh, setFresh] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  async function load() {
    const { data } = await api.GET("/v1/tokens");
    if (data) setTokens(data);
  }
  useEffect(() => {
    load();
  }, []);

  async function create(e: FormEvent) {
    e.preventDefault();
    setErr(null);
    if (!name.trim()) return;
    const { data, error } = await api.POST("/v1/tokens", { body: { name } });
    if (error) {
      setErr(msg(error));
      toast(msg(error), "error");
    } else if (data) {
      setFresh(data.token);
      toast(t("Token “{name}” created", { name }));
      setName("");
      load();
    }
  }

  async function revoke(id: string) {
    await api.DELETE("/v1/tokens/{token_id}", {
      params: { path: { token_id: id } },
    });
    toast(t("Token revoked"), "info");
    load();
  }

  return (
    <div className="card">
      <h2>
        <span className="h2-ic">
          <Icon name="key" size={16} />
        </span>
        {t("API tokens")}
      </h2>
      <p className="muted">
        {t("Personal tokens for scripts and integrations. Send as")}{" "}
        <code>Authorization: Bearer &lt;token&gt;</code> {/* i18n-ignore: API syntax */}
        {t(". They act as you, with your permissions.")}
      </p>
      {fresh && (
        <div className="token-reveal">
          <strong>{t("Copy your new token now — it won't be shown again:")}</strong>
          <pre>{fresh}</pre>
          <button
            onClick={() => {
              navigator.clipboard?.writeText(fresh);
              toast(t("Token copied to clipboard"));
            }}
          >
            <Icon name="clipboard" size={15} /> {t("Copy")}
          </button>{" "}
          <button className="ghost" onClick={() => setFresh(null)}>
            {t("Done")}
          </button>
        </div>
      )}
      <ul>
        {tokens.map((tk) => (
          <li key={tk.id} style={{ cursor: "default", display: "block" }}>
            <code>{tk.prefix}…</code> {tk.name}{" "}
            <span className="muted">
              · {t("created")} {tk.created_at.slice(0, 10)}
              {tk.last_used_at
                ? t(" · last used {date}", { date: tk.last_used_at.slice(0, 10) })
                : t(" · never used")}
              {tk.expires_at ? t(" · expires {date}", { date: tk.expires_at.slice(0, 10) }) : ""}
            </span>{" "}
            <button
              className="ghost chip-x"
              title={t("Revoke token")}
              onClick={() => revoke(tk.id)}
            >
              <Icon name="trash" size={15} />
            </button>
          </li>
        ))}
        {tokens.length === 0 && <li className="muted">{t("No tokens yet.")}</li>}
      </ul>
      <form onSubmit={create} className="row">
        <div>
          <label>{t("New token name")}</label>
          <input value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        <button type="submit">{t("Create token")}</button>
      </form>
      {err && <div className="err">{err}</div>}
    </div>
  );
}

function SettingsPanel() {
  const toast = useToast();
  const [settings, setSettings] = useState<EmailSettings | null>(null);
  const [fromName, setFromName] = useState("");
  const [replyTo, setReplyTo] = useState("");
  const [note, setNote] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  async function load() {
    const { data } = await api.GET("/v1/settings/email");
    if (data) {
      setSettings(data);
      setFromName(data.from_name ?? "");
      setReplyTo(data.reply_to ?? "");
    }
  }
  useEffect(() => {
    load();
  }, []);

  // Admin-only: the API returns 403 for non-admins, so nothing loads.
  if (!settings) return null;

  async function save(e: FormEvent) {
    e.preventDefault();
    setErr(null);
    setNote(null);
    const { data, error } = await api.PUT("/v1/settings/email", {
      body: { from_name: fromName || null, reply_to: replyTo || null },
    });
    if (error) {
      setErr(msg(error));
      toast(msg(error), "error");
    } else if (data) {
      setSettings(data);
      setNote(t("Saved."));
      toast(t("Email settings saved"));
    }
  }

  async function sendTest() {
    setErr(null);
    setNote(null);
    const { data, error } = await api.POST("/v1/settings/email/test", {});
    if (error) {
      setErr(msg(error));
      toast(msg(error), "error");
    } else if (data) {
      setNote(t("Test email sent to {email}.", { email: data.sent_to }));
      toast(t("Test email sent to {email}", { email: data.sent_to }));
    }
  }

  return (
    <div className="card">
      <h2>
        <span className="h2-ic">
          <Icon name="mail" size={16} />
        </span>
        {t("Email settings")}
      </h2>
      <p className="muted">
        {t("Sent from")} <code>{settings.effective_from}</code>{" "}
        {t("(set by the instance admin). Your organisation can customise the display name and reply-to.")}
      </p>
      <form onSubmit={save}>
        <label>{t("Sender display name")}</label>
        <input
          placeholder={settings.app_name}
          value={fromName}
          onChange={(e) => setFromName(e.target.value)}
        />
        <label>{t("Reply-to address")}</label>
        <input
          placeholder={t("(none)")}
          value={replyTo}
          onChange={(e) => setReplyTo(e.target.value)}
        />
        <button type="submit">{t("Save")}</button>{" "}
        <button type="button" className="ghost" onClick={sendTest}>
          {t("Send test email")}
        </button>
      </form>
      {note && <div className="note">{note}</div>}
      {err && <div className="err">{err}</div>}

      <div style={{ marginTop: 24, paddingTop: 20, borderTop: "1px solid var(--line)" }}>
        <h2 style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <span className="h2-ic">
            <Icon name="download" size={16} />
          </span>
          {t("Data export")}
        </h2>
        <p className="muted">
          {t("Download your organisation's content as JSON — no lock-in, ever.")}
        </p>
        <a className="btn ghost" href="/v1/export" style={{ marginTop: 4 }}>
          <Icon name="download" size={15} /> {t("Export all data (JSON)")}
        </a>
      </div>
    </div>
  );
}

function prettyBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

function Attachments({ pageId }: { pageId: string }) {
  const [files, setFiles] = useState<Attachment[]>([]);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  async function load() {
    const { data } = await api.GET("/v1/pages/{page_id}/attachments", {
      params: { path: { page_id: pageId } },
    });
    if (data) setFiles(data);
  }
  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pageId]);

  async function upload(e: FormEvent) {
    e.preventDefault();
    const input = (e.currentTarget as HTMLFormElement).elements.namedItem(
      "file",
    ) as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    setBusy(true);
    setErr(null);
    // Raw binary upload — openapi-fetch is JSON-oriented, so use fetch directly.
    const res = await fetch(
      `/v1/pages/${pageId}/attachments?filename=${encodeURIComponent(file.name)}`,
      {
        method: "POST",
        credentials: "include",
        headers: { "Content-Type": file.type || "application/octet-stream" },
        body: file,
      },
    );
    setBusy(false);
    if (!res.ok) {
      setErr(res.status === 413 ? t("File too large.") : t("Upload failed ({status}).", { status: res.status }));
      return;
    }
    input.value = "";
    load();
  }

  async function del(id: string) {
    await api.DELETE("/v1/attachments/{attachment_id}", {
      params: { path: { attachment_id: id } },
    });
    load();
  }

  return (
    <div className="card">
      <h2>
        <span className="h2-ic">
          <Icon name="paperclip" size={16} />
        </span>
        {t("Attachments")}
      </h2>
      <ul>
        {files.map((f) => (
          <li key={f.id} style={{ cursor: "default", display: "block" }}>
            <a href={`/v1/attachments/${f.id}`} target="_blank" rel="noreferrer">
              {f.filename}
            </a>{" "}
            <span className="muted">({prettyBytes(f.byte_size)})</span>{" "}
            <button
              className="ghost chip-x"
              title={t("Delete attachment")}
              onClick={() => del(f.id)}
            >
              <Icon name="close" size={14} />
            </button>
          </li>
        ))}
        {files.length === 0 && <li className="muted">{t("No attachments yet.")}</li>}
      </ul>
      <form onSubmit={upload} className="row">
        <input type="file" name="file" className="file-field" />
        <button type="submit" disabled={busy}>
          {busy ? t("Uploading…") : t("Upload")}
        </button>
      </form>
      {err && <div className="err">{err}</div>}
    </div>
  );
}

function Comments({ pageId }: { pageId: string }) {
  const [comments, setComments] = useState<Comment[]>([]);
  const [body, setBody] = useState("");

  async function load() {
    const { data } = await api.GET("/v1/pages/{page_id}/comments", {
      params: { path: { page_id: pageId } },
    });
    if (data) setComments(data);
  }
  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pageId]);

  async function add(e: FormEvent) {
    e.preventDefault();
    if (!body.trim()) return;
    const { error } = await api.POST("/v1/pages/{page_id}/comments", {
      params: { path: { page_id: pageId } },
      body: { body },
    });
    if (!error) {
      setBody("");
      load();
    }
  }
  async function del(id: string) {
    await api.DELETE("/v1/comments/{comment_id}", {
      params: { path: { comment_id: id } },
    });
    load();
  }

  return (
    <div className="card">
      <h2>
        <span className="h2-ic">
          <Icon name="message" size={16} />
        </span>
        {t("Comments")}
      </h2>
      <ul>
        {comments.map((c) => (
          <li key={c.id} style={{ cursor: "default", display: "block" }}>
            <span className="muted">
              {c.author_name} · {c.created_at.slice(0, 16).replace("T", " ")}
            </span>
            <div>
              {c.body}{" "}
              <button
                className="ghost chip-x"
                title={t("Delete comment")}
                onClick={() => del(c.id)}
              >
                <Icon name="close" size={14} />
              </button>
            </div>
          </li>
        ))}
        {comments.length === 0 && <li className="muted">{t("No comments yet.")}</li>}
      </ul>
      <form onSubmit={add} className="row">
        <div style={{ flex: 3 }}>
          <input
            placeholder={t("Add a comment…")}
            value={body}
            onChange={(e) => setBody(e.target.value)}
          />
        </div>
        <button type="submit">{t("Comment")}</button>
      </form>
    </div>
  );
}

function GroupsPanel() {
  const toast = useToast();
  const [groups, setGroups] = useState<Group[]>([]);
  const [members, setMembers] = useState<Member[]>([]);
  const [name, setName] = useState("");
  const [selected, setSelected] = useState("");
  const [groupMembers, setGroupMembers] = useState<GroupMember[]>([]);
  const [addUser, setAddUser] = useState("");
  const [err, setErr] = useState<string | null>(null);

  async function load() {
    const g = await api.GET("/v1/groups");
    if (g.data) setGroups(g.data);
    const m = await api.GET("/v1/members");
    if (m.data) setMembers(m.data);
  }
  useEffect(() => {
    load();
  }, []);

  async function loadMembers(id: string) {
    setSelected(id);
    const { data } = await api.GET("/v1/groups/{group_id}/members", {
      params: { path: { group_id: id } },
    });
    setGroupMembers(data ?? []);
  }
  async function create(e: FormEvent) {
    e.preventDefault();
    if (!name.trim()) return;
    const { error } = await api.POST("/v1/groups", { body: { name } });
    if (error) {
      setErr(msg(error));
      toast(msg(error), "error");
    } else {
      toast(t("Created team “{name}”", { name }));
      setName("");
      load();
    }
  }
  async function del(id: string) {
    await api.DELETE("/v1/groups/{group_id}", { params: { path: { group_id: id } } });
    if (selected === id) {
      setSelected("");
      setGroupMembers([]);
    }
    load();
  }
  async function addMember(e: FormEvent) {
    e.preventDefault();
    if (!selected || !addUser) return;
    await api.POST("/v1/groups/{group_id}/members", {
      params: { path: { group_id: selected } },
      body: { user_id: addUser },
    });
    setAddUser("");
    loadMembers(selected);
  }
  async function removeMember(uid: string) {
    await api.DELETE("/v1/groups/{group_id}/members/{user_id}", {
      params: { path: { group_id: selected, user_id: uid } },
    });
    loadMembers(selected);
  }

  return (
    <div className="card">
      <h2>
        <span className="h2-ic">
          <Icon name="users" size={16} />
        </span>
        {t("Teams")}
      </h2>
      <ul>
        {groups.map((g) => (
          <li key={g.id} onClick={() => loadMembers(g.id)}>
            <span>
              <span className="list-ic">
                <Icon name="users" size={15} />
              </span>
              {g.name}
            </span>
            <button
              className="ghost chip-x"
              title={t("Delete team")}
              onClick={(e) => {
                e.stopPropagation();
                del(g.id);
              }}
            >
              <Icon name="trash" size={15} />
            </button>
          </li>
        ))}
        {groups.length === 0 && <li className="muted">{t("No teams yet.")}</li>}
      </ul>
      <form onSubmit={create} className="row">
        <div style={{ flex: 2 }}>
          <input
            placeholder={t("New team name…")}
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
        </div>
        <button type="submit">{t("Create team")}</button>
      </form>
      {selected && (
        <div>
          <h3>{t("Members of")} {groups.find((g) => g.id === selected)?.name}</h3>
          <ul>
            {groupMembers.map((m) => (
              <li key={m.user_id} style={{ cursor: "default" }}>
                {m.email}
                <button
                  className="ghost chip-x"
                  title={t("Remove from team")}
                  onClick={() => removeMember(m.user_id)}
                >
                  <Icon name="close" size={14} />
                </button>
              </li>
            ))}
            {groupMembers.length === 0 && <li className="muted">{t("No members.")}</li>}
          </ul>
          <form onSubmit={addMember} className="row">
            <div>
              <label>{t("Add member")}</label>
              <Select
                value={addUser}
                placeholder={t("Select…")}
                ariaLabel={t("Add member")}
                onChange={setAddUser}
                options={members.map((m) => ({ value: m.user_id, label: m.email }))}
              />
            </div>
            <button type="submit">{t("Add")}</button>
          </form>
        </div>
      )}
      {err && <div className="err">{err}</div>}
    </div>
  );
}


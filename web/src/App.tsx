import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { EditorContent, useEditor } from "@tiptap/react";
import StarterKit from "@tiptap/starter-kit";
import { Markdown } from "tiptap-markdown";
import {
  DndContext,
  useDraggable,
  useDroppable,
  type DragEndEvent,
} from "@dnd-kit/core";
import { api } from "./api/client";
import type { components } from "./api/schema";
import { Icon } from "./icons";
import { useToast } from "./toast";

type Space = components["schemas"]["Space"];
type Page = components["schemas"]["Page"];
type Auth = components["schemas"]["AuthResponse"];
type Member = components["schemas"]["Member"];
type GrantRow = components["schemas"]["GrantRow"];
type Card = components["schemas"]["Card"];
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
        <div className="muted">Loading…</div>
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
          plan0
        </div>
        <div className="auth-tag">
          Planning &amp; collaboration for mission-driven teams
        </div>
        {children}
      </div>
    </div>
  );
}

function initialsOf(s: string): string {
  const parts = s.trim().split(/[\s@._-]+/).filter(Boolean);
  if (parts.length === 0) return "U";
  return (parts[0][0] + (parts[1]?.[0] ?? "")).toUpperCase();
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
          <h2>Invitation unavailable</h2>
          <p className="muted">
            This invitation link is invalid, expired, or already used.
          </p>
          <button className="ghost" onClick={onDismiss}>
            Continue
          </button>
        </div>
      </AuthShell>
    );
  }
  if (!info)
    return (
      <AuthShell>
        <div className="card">Loading invitation…</div>
      </AuthShell>
    );

  return (
    <AuthShell>
      <form onSubmit={accept} className="card">
      <h2>Join {info.org_name}</h2>
      <p className="muted">
        Invited as <strong>{info.role}</strong> · {info.email}
      </p>
      {info.needs_account && (
        <>
          <label>Your name</label>
          <input
            value={displayName}
            onChange={(e) => setDisplayName(e.target.value)}
          />
        </>
      )}
      <label>{info.needs_account ? "Create a password" : "Your password"}</label>
      <input
        type="password"
        value={password}
        onChange={(e) => setPassword(e.target.value)}
      />
      <button type="submit">
        {info.needs_account ? "Create account & join" : "Join"}
      </button>{" "}
      <button type="button" className="ghost" onClick={onDismiss}>
        Cancel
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
        <h2>{mode === "login" ? "Welcome back" : "Create your organisation"}</h2>
        <p className="muted" style={{ marginTop: 4, marginBottom: 4 }}>
          {mode === "login"
            ? "Log in to your workspace."
            : "Set up a workspace for your team in seconds."}
        </p>
        <form onSubmit={submit}>
        {mode === "signup" && (
          <>
            <label>Org name</label>
            <input value={orgName} onChange={(e) => setOrgName(e.target.value)} />
            <label>Your name</label>
            <input value={displayName} onChange={(e) => setDisplayName(e.target.value)} />
          </>
        )}
        <label>Email</label>
        <input type="email" value={email} onChange={(e) => setEmail(e.target.value)} />
        <label>Password</label>
        <input
          type="password"
          value={password}
          onChange={(e) => setPassword(e.target.value)}
        />
        <button type="submit" className="btn-block" style={{ marginTop: 16 }}>
          {mode === "login" ? "Log in" : "Create workspace"}
        </button>
        {err && <div className="err">{err}</div>}
        <div className="auth-switch">
          {mode === "login" ? "New to plan0?" : "Already have an account?"}{" "}
          <button
            type="button"
            className="linklike"
            onClick={() => setMode(mode === "login" ? "signup" : "login")}
          >
            {mode === "login" ? "Create an organisation" : "Log in"}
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
        toast(`Created “${data.name}”`);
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
      toast(`Created “${name}”`);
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
    if (gone) toast(`Deleted “${gone.name}”`, "info");
    loadSpaces();
  }

  const [view, setView] = useState<"home" | "settings">("home");
  const [meName, setMeName] = useState("");
  const [q, setQ] = useState("");
  const [results, setResults] = useState<SearchResult[]>([]);

  useEffect(() => {
    api.GET("/v1/members").then(({ data }) => {
      const m = data?.find((x) => x.user_id === me.user_id);
      if (m) setMeName(m.display_name || m.email);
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

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="side-brand">
          <span className="brand-mark">
            <Icon name="branch" size={17} />
          </span>{" "}
          plan0
        </div>
        <form className="side-search" onSubmit={doSearch}>
          <span className="srch-ic">
            <Icon name="search" size={15} />
          </span>
          <input
            placeholder="Search pages…"
            value={q}
            onChange={(e) => setQ(e.target.value)}
          />
        </form>
        <nav className="side-nav">
          <div className="side-label">Spaces</div>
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
          {spaces.length === 0 && <div className="side-empty">No spaces yet</div>}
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
            <span className="side-item-tx">New space</span>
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
            <span className="side-item-tx">Settings</span>
          </button>
          <div className="side-user">
            <div className="side-user-ava">{initialsOf(meName || "U")}</div>
            <div className="side-user-meta">
              <div className="side-user-name">{meName || "Signed in"}</div>
              <div className="side-user-sub">
                tenant {me.tenant_id.slice(0, 8)}…
              </div>
            </div>
            <button className="btn-icon" title="Log out" onClick={logout}>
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
        ) : view === "settings" ? (
          <>
            <div className="topbar">
              <span className="crumb">
                <b>Settings</b>
              </span>
            </div>
            <div className="content">
              <div className="page-head">
                <h1>Settings</h1>
                <div className="sub">
                  Members, teams, access tokens, and organisation preferences.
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
                <b>Spaces</b>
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
          <h1>Spaces</h1>
          <div className="head-actions">
            <button onClick={() => setCreating((c) => !c)}>
              {creating ? (
                <>
                  <Icon name="close" size={15} /> Close
                </>
              ) : (
                <>
                  <Icon name="plus" size={15} /> New space
                </>
              )}
            </button>
          </div>
        </div>
        <div className="sub">
          A space per team or initiative — each has a kanban board and shared
          documents.
        </div>
      </div>

      {results.length > 0 && (
        <div className="section">
          <div className="section-head">
            <h2>Search results</h2>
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
                    in {spaces.find((s) => s.id === r.space_id)?.name ?? "a space"}
                  </span>
                </li>
              ))}
            </ul>
          </div>
        </div>
      )}

      {creating && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2>Create a space</h2>
          {templates.length > 0 && (
            <>
              <p className="muted">
                Start from a template — it seeds starter pages for you:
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
                …or start from blank:
              </p>
            </>
          )}
          <form onSubmit={onCreate}>
            <div className="row">
              <div>
                <label>Name</label>
                <input
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder="e.g. Fundraising"
                />
              </div>
              <div>
                <label>Slug</label>
                <input
                  value={slug}
                  onChange={(e) => setSlug(e.target.value)}
                  placeholder="fundraising"
                />
              </div>
              <button type="submit">Create</button>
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
                  title="Delete space"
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
            <Icon name="plus" size={16} /> New space
          </button>
        </div>
      ) : (
        !creating && (
          <div className="empty">
            <div className="em-ic">
              <Icon name="grid" size={22} />
            </div>
            <div className="em-title">No spaces yet</div>
            <div className="em-sub">
              Create your first space to start a board and shared docs.
            </div>
            <div style={{ marginTop: 14 }}>
              <button onClick={() => setCreating(true)}>
                <Icon name="plus" size={15} /> Create your first space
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
      setNote(`Invitation sent to ${inviteEmail}.`);
      toast(`Invitation sent to ${inviteEmail}`);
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
      toast(`Added ${email}`);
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
        Members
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
              remove
            </button>
          </li>
        ))}
      </ul>
      <form onSubmit={add} className="row">
        <div>
          <label>Add member by email</label>
          <input type="email" value={email} onChange={(e) => setEmail(e.target.value)} />
        </div>
        <div>
          <label>Role</label>
          <select
            value={role}
            onChange={(e) => setRole(e.target.value as "member" | "admin")}
          >
            <option value="member">member</option>
            <option value="admin">admin</option>
          </select>
        </div>
        <button type="submit">Add</button>
      </form>

      <h2>
        <span className="h2-ic">
          <Icon name="mail" size={16} />
        </span>
        Invitations
      </h2>
      <p className="muted">
        Invite someone who doesn't have an account yet — they'll get an email
        with a link to join.
      </p>
      <ul>
        {invites
          .filter((i) => !i.accepted)
          .map((i) => (
            <li key={i.id} style={{ cursor: "default" }}>
              <span>
                {i.email}{" "}
                <span className="muted">
                  · <span className="pill">{i.role}</span> · pending
                </span>
              </span>
              <button className="ghost" onClick={() => revokeInvite(i.id)}>
                revoke
              </button>
            </li>
          ))}
        {invites.filter((i) => !i.accepted).length === 0 && (
          <li className="muted">No pending invitations.</li>
        )}
      </ul>
      <form onSubmit={invite} className="row">
        <div>
          <label>Invite by email</label>
          <input
            type="email"
            value={inviteEmail}
            onChange={(e) => setInviteEmail(e.target.value)}
          />
        </div>
        <div>
          <label>Role</label>
          <select
            value={inviteRole}
            onChange={(e) =>
              setInviteRole(e.target.value as "member" | "admin")
            }
          >
            <option value="member">member</option>
            <option value="admin">admin</option>
          </select>
        </div>
        <button type="submit">Send invite</button>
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

  async function togglePrivacy() {
    const { data, error } = await api.PUT("/v1/spaces/{space_id}/privacy", {
      params: { path: { space_id: space.id } },
      body: { is_private: !isPrivate },
    });
    if (error) setErr(msg(error));
    else if (data) {
      setIsPrivate(data.is_private);
      toast(data.is_private ? "Space is now restricted" : "Space is now open");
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
        toast(`Created “${data.title}”`);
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

  return (
    <>
      <div className="topbar">
        <button className="btn-icon" onClick={onBack} title="Back to spaces">
          <Icon name="back" size={16} />
        </button>
        <span className="crumb">
          <span style={{ cursor: "pointer" }} onClick={onBack}>
            Spaces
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
              {isPrivate ? "Restricted" : "Open"}
            </span>
            <div className="head-actions">
              <button className="ghost" onClick={togglePrivacy}>
                <Icon name={isPrivate ? "unlock" : "lock"} size={15} />
                {isPrivate ? "Make open" : "Make restricted"}
              </button>
            </div>
          </div>
          <div className="sub">
            {isPrivate
              ? "Only org admins and invited people can see this space."
              : "Open to everyone in your organisation."}
          </div>
        </div>

        <div className="section">
          <div className="section-head">
            <h2>Board</h2>
          </div>
          <Board spaceId={space.id} />
        </div>

        <div className="section">
          <div className="section-head">
            <h2>Pages</h2>
            <span className="count">{pages.length}</span>
            <div className="head-actions">
              <button
                className="ghost"
                onClick={() => setAddingPage((v) => !v)}
              >
                {addingPage ? (
                  <>
                    <Icon name="close" size={15} /> Close
                  </>
                ) : (
                  <>
                    <Icon name="plus" size={15} /> New page
                  </>
                )}
              </button>
            </div>
          </div>
          {addingPage && (
            <form onSubmit={createPage} className="card" style={{ marginBottom: 12 }}>
              <label>Page title</label>
              <div className="row">
                <div>
                  <input
                    value={title}
                    onChange={(e) => setTitle(e.target.value)}
                    placeholder="e.g. Q1 plan"
                    autoFocus
                  />
                </div>
                <button type="submit">Create page</button>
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
                <div className="em-title">No pages yet</div>
                <div className="em-sub">
                  Pages are shared documents — notes, plans, proposals.
                </div>
                <div style={{ marginTop: 14 }}>
                  <button onClick={() => setAddingPage(true)}>
                    <Icon name="plus" size={15} /> Create a page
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
      toast("Page saved");
    }
  }

  async function del() {
    await api.DELETE("/v1/pages/{page_id}", {
      params: { path: { page_id: page.id } },
    });
    toast(`Deleted “${page.title}”`, "info");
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
      toast(data.is_private ? "Page is now private" : "Page is now public");
    }
  }

  return (
    <>
      <div className="topbar">
        <button className="btn-icon" onClick={onBack} title="Back to pages">
          <Icon name="back" size={16} />
        </button>
        <span className="crumb">
          <span style={{ cursor: "pointer" }} onClick={onBack}>
            Pages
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
                Private
              </span>
            )}
            {!editing && (
              <div className="head-actions">
                <button onClick={() => setEditing(true)}>
                  <Icon name="edit" size={15} /> Edit
                </button>
                <button className="ghost" onClick={togglePrivacy}>
                  <Icon name={page.is_private ? "unlock" : "lock"} size={15} />
                  {page.is_private ? "Make public" : "Make private"}
                </button>
                <button className="ghost" onClick={del}>
                  <Icon name="trash" size={15} /> Delete
                </button>
              </div>
            )}
          </div>
          {page.is_private && (
            <div className="sub">
              Only people granted access and space managers can see this page.
            </div>
          )}
        </div>

        {editing ? (
          <MarkdownEditor
            initial={page.body}
            onSave={save}
            onCancel={() => setEditing(false)}
          />
        ) : (
          <div className="prose card">
            <ReactMarkdown remarkPlugins={[remarkGfm]}>
              {page.body || "_This page is empty._"}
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

function MarkdownEditor({
  initial,
  onSave,
  onCancel,
}: {
  initial: string;
  onSave: (md: string) => void;
  onCancel: () => void;
}) {
  const editor = useEditor({
    extensions: [StarterKit, Markdown],
    content: initial,
  });
  if (!editor) return null;
  return (
    <div>
      <div className="editor card">
        <EditorContent editor={editor} />
      </div>
      <div className="row">
        <button
          onClick={() =>
            onSave(
              (
                editor.storage as unknown as {
                  markdown: { getMarkdown(): string };
                }
              ).markdown.getMarkdown(),
            )
          }
        >
          <Icon name="check" size={15} /> Save
        </button>
        <button className="ghost" onClick={onCancel}>
          Cancel
        </button>
      </div>
    </div>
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
        Share
      </h2>
      <ul>
        {shareable.map((g, i) => (
          <li key={i} style={{ cursor: "default" }}>
            <span className="muted">
              {labelOf(g)} · {g.relation}
            </span>{" "}
            <button className="ghost" onClick={() => revoke(g)}>
              revoke
            </button>
          </li>
        ))}
        {shareable.length === 0 && <li className="muted">No grants.</li>}
      </ul>
      <form onSubmit={add} className="row">
        <div>
          <label>Type</label>
          <select
            value={kind}
            onChange={(e) => {
              setKind(e.target.value as "user" | "group");
              setSubjectId("");
            }}
          >
            <option value="user">Person</option>
            <option value="group">Team</option>
          </select>
        </div>
        <div>
          <label>{kind === "user" ? "Person" : "Team"}</label>
          <select value={subjectId} onChange={(e) => setSubjectId(e.target.value)}>
            <option value="">Select…</option>
            {kind === "user"
              ? members.map((m) => (
                  <option key={m.user_id} value={m.user_id}>
                    {m.email}
                  </option>
                ))
              : groups.map((gr) => (
                  <option key={gr.id} value={gr.id}>
                    {gr.name}
                  </option>
                ))}
          </select>
        </div>
        <div>
          <label>Access</label>
          <select value={relation} onChange={(e) => setRelation(e.target.value)}>
            {relations.map((r) => (
              <option key={r} value={r}>
                {r}
              </option>
            ))}
          </select>
        </div>
        <button type="submit">Grant</button>
      </form>
      {err && <div className="err">{err}</div>}
    </div>
  );
}

const COLUMNS: { key: string; label: string }[] = [
  { key: "todo", label: "To do" },
  { key: "doing", label: "Doing" },
  { key: "done", label: "Done" },
];

function Board({ spaceId }: { spaceId: string }) {
  const [cards, setCards] = useState<Card[]>([]);
  const [title, setTitle] = useState("");
  const [err, setErr] = useState<string | null>(null);

  async function load() {
    const { data, error } = await api.GET("/v1/spaces/{space_id}/cards", {
      params: { path: { space_id: spaceId } },
    });
    if (data) setCards(data);
    else setErr(msg(error));
  }
  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [spaceId]);

  async function addCard(e: FormEvent) {
    e.preventDefault();
    if (!title.trim()) return;
    const { error } = await api.POST("/v1/spaces/{space_id}/cards", {
      params: { path: { space_id: spaceId } },
      body: { title },
    });
    if (error) setErr(msg(error));
    else {
      setTitle("");
      load();
    }
  }

  async function onDragEnd(ev: DragEndEvent) {
    const cardId = String(ev.active.id);
    const toStatus = ev.over ? String(ev.over.id) : undefined;
    const card = cards.find((c) => c.id === cardId);
    if (!toStatus || !card || card.status === toStatus) return;
    const maxPos = Math.max(
      0,
      ...cards.filter((c) => c.status === toStatus).map((c) => c.position),
    );
    setCards((cs) => cs.map((c) => (c.id === cardId ? { ...c, status: toStatus } : c)));
    await api.PUT("/v1/cards/{card_id}", {
      params: { path: { card_id: cardId } },
      body: { title: card.title, status: toStatus, position: maxPos + 1 },
    });
    load();
  }

  async function del(id: string) {
    await api.DELETE("/v1/cards/{card_id}", { params: { path: { card_id: id } } });
    load();
  }

  return (
    <div className="board-wrap">
      <form onSubmit={addCard} className="row board-add">
        <div style={{ flex: 1 }}>
          <input
            placeholder="Add a card…"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
          />
        </div>
        <button type="submit">
          <Icon name="plus" size={15} /> Add
        </button>
      </form>
      <DndContext onDragEnd={onDragEnd}>
        <div className="board">
          {COLUMNS.map((col) => {
            const items = cards.filter((c) => c.status === col.key);
            return (
              <Column
                key={col.key}
                id={col.key}
                label={col.label}
                count={items.length}
              >
                {items.map((c) => (
                  <CardChip key={c.id} card={c} onDelete={() => del(c.id)} />
                ))}
                {items.length === 0 && (
                  <div
                    className="faint"
                    style={{ fontSize: 12.5, padding: "4px 2px" }}
                  >
                    Drop cards here
                  </div>
                )}
              </Column>
            );
          })}
        </div>
      </DndContext>
      {err && <div className="err">{err}</div>}
    </div>
  );
}

function Column({
  id,
  label,
  count,
  children,
}: {
  id: string;
  label: string;
  count: number;
  children: ReactNode;
}) {
  const { setNodeRef, isOver } = useDroppable({ id });
  return (
    <div ref={setNodeRef} className={"column" + (isOver ? " over" : "")}>
      <div className="column-head">
        <h3>{label}</h3>
        <span className="col-count">{count}</span>
      </div>
      {children}
    </div>
  );
}

function CardChip({ card, onDelete }: { card: Card; onDelete: () => void }) {
  const { attributes, listeners, setNodeRef, transform } = useDraggable({ id: card.id });
  const style = transform
    ? { transform: `translate(${transform.x}px, ${transform.y}px)` }
    : undefined;
  return (
    <div ref={setNodeRef} style={style} className="chip" {...listeners} {...attributes}>
      <span>{card.title}</span>
      <button
        className="ghost chip-x"
        title="Delete card"
        onPointerDown={(e) => e.stopPropagation()}
        onClick={onDelete}
      >
        <Icon name="close" size={14} />
      </button>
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
      toast(`Token “${name}” created`);
      setName("");
      load();
    }
  }

  async function revoke(id: string) {
    await api.DELETE("/v1/tokens/{token_id}", {
      params: { path: { token_id: id } },
    });
    toast("Token revoked", "info");
    load();
  }

  return (
    <div className="card">
      <h2>
        <span className="h2-ic">
          <Icon name="key" size={16} />
        </span>
        API tokens
      </h2>
      <p className="muted">
        Personal tokens for scripts and integrations. Send as{" "}
        <code>Authorization: Bearer &lt;token&gt;</code>. They act as you, with
        your permissions.
      </p>
      {fresh && (
        <div className="token-reveal">
          <strong>Copy your new token now — it won't be shown again:</strong>
          <pre>{fresh}</pre>
          <button
            onClick={() => {
              navigator.clipboard?.writeText(fresh);
              toast("Token copied to clipboard");
            }}
          >
            <Icon name="clipboard" size={15} /> Copy
          </button>{" "}
          <button className="ghost" onClick={() => setFresh(null)}>
            Done
          </button>
        </div>
      )}
      <ul>
        {tokens.map((t) => (
          <li key={t.id} style={{ cursor: "default", display: "block" }}>
            <code>{t.prefix}…</code> {t.name}{" "}
            <span className="muted">
              · created {t.created_at.slice(0, 10)}
              {t.last_used_at
                ? ` · last used ${t.last_used_at.slice(0, 10)}`
                : " · never used"}
              {t.expires_at ? ` · expires ${t.expires_at.slice(0, 10)}` : ""}
            </span>{" "}
            <button
              className="ghost chip-x"
              title="Revoke token"
              onClick={() => revoke(t.id)}
            >
              <Icon name="trash" size={15} />
            </button>
          </li>
        ))}
        {tokens.length === 0 && <li className="muted">No tokens yet.</li>}
      </ul>
      <form onSubmit={create} className="row">
        <div>
          <label>New token name</label>
          <input value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        <button type="submit">Create token</button>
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
      setNote("Saved.");
      toast("Email settings saved");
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
      setNote(`Test email sent to ${data.sent_to}.`);
      toast(`Test email sent to ${data.sent_to}`);
    }
  }

  return (
    <div className="card">
      <h2>
        <span className="h2-ic">
          <Icon name="mail" size={16} />
        </span>
        Email settings
      </h2>
      <p className="muted">
        Sent from <code>{settings.effective_from}</code> (set by the instance
        admin). Your organisation can customise the display name and reply-to.
      </p>
      <form onSubmit={save}>
        <label>Sender display name</label>
        <input
          placeholder={settings.app_name}
          value={fromName}
          onChange={(e) => setFromName(e.target.value)}
        />
        <label>Reply-to address</label>
        <input
          placeholder="(none)"
          value={replyTo}
          onChange={(e) => setReplyTo(e.target.value)}
        />
        <button type="submit">Save</button>{" "}
        <button type="button" className="ghost" onClick={sendTest}>
          Send test email
        </button>
      </form>
      {note && <div className="note">{note}</div>}
      {err && <div className="err">{err}</div>}

      <div style={{ marginTop: 24, paddingTop: 20, borderTop: "1px solid var(--line)" }}>
        <h2 style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <span className="h2-ic">
            <Icon name="download" size={16} />
          </span>
          Data export
        </h2>
        <p className="muted">
          Download your organisation's content as JSON — no lock-in, ever.
        </p>
        <a className="btn ghost" href="/v1/export" style={{ marginTop: 4 }}>
          <Icon name="download" size={15} /> Export all data (JSON)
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
      setErr(res.status === 413 ? "File too large." : `Upload failed (${res.status}).`);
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
        Attachments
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
              title="Delete attachment"
              onClick={() => del(f.id)}
            >
              <Icon name="close" size={14} />
            </button>
          </li>
        ))}
        {files.length === 0 && <li className="muted">No attachments yet.</li>}
      </ul>
      <form onSubmit={upload} className="row">
        <input type="file" name="file" />
        <button type="submit" disabled={busy}>
          {busy ? "Uploading…" : "Upload"}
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
        Comments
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
                title="Delete comment"
                onClick={() => del(c.id)}
              >
                <Icon name="close" size={14} />
              </button>
            </div>
          </li>
        ))}
        {comments.length === 0 && <li className="muted">No comments yet.</li>}
      </ul>
      <form onSubmit={add} className="row">
        <div style={{ flex: 3 }}>
          <input
            placeholder="Add a comment…"
            value={body}
            onChange={(e) => setBody(e.target.value)}
          />
        </div>
        <button type="submit">Comment</button>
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
      toast(`Created team “${name}”`);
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
        Teams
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
              title="Delete team"
              onClick={(e) => {
                e.stopPropagation();
                del(g.id);
              }}
            >
              <Icon name="trash" size={15} />
            </button>
          </li>
        ))}
        {groups.length === 0 && <li className="muted">No teams yet.</li>}
      </ul>
      <form onSubmit={create} className="row">
        <div style={{ flex: 2 }}>
          <input
            placeholder="New team name…"
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
        </div>
        <button type="submit">Create team</button>
      </form>
      {selected && (
        <div>
          <h3>Members of {groups.find((g) => g.id === selected)?.name}</h3>
          <ul>
            {groupMembers.map((m) => (
              <li key={m.user_id} style={{ cursor: "default" }}>
                {m.email}
                <button
                  className="ghost chip-x"
                  title="Remove from team"
                  onClick={() => removeMember(m.user_id)}
                >
                  <Icon name="close" size={14} />
                </button>
              </li>
            ))}
            {groupMembers.length === 0 && <li className="muted">No members.</li>}
          </ul>
          <form onSubmit={addMember} className="row">
            <div>
              <label>Add member</label>
              <select value={addUser} onChange={(e) => setAddUser(e.target.value)}>
                <option value="">Select…</option>
                {members.map((m) => (
                  <option key={m.user_id} value={m.user_id}>
                    {m.email}
                  </option>
                ))}
              </select>
            </div>
            <button type="submit">Add</button>
          </form>
        </div>
      )}
      {err && <div className="err">{err}</div>}
    </div>
  );
}

function msg(error: unknown): string {
  if (error && typeof error === "object" && "error" in error) {
    return String((error as { error: unknown }).error);
  }
  return "Something went wrong";
}

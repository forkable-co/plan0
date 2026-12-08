import { useEffect, useState, type FormEvent } from "react";
import { api } from "./api/client";
import type { components } from "./api/schema";

type Space = components["schemas"]["Space"];
type Page = components["schemas"]["Page"];
type Auth = components["schemas"]["AuthResponse"];

export function App() {
  const [me, setMe] = useState<Auth | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    api.GET("/v1/auth/me").then(({ data }) => {
      if (data) setMe(data);
      setLoading(false);
    });
  }, []);

  if (loading) return <div className="wrap">Loading…</div>;
  return (
    <div className="wrap">
      <h1>plan0</h1>
      {me ? (
        <Workspace me={me} onLogout={() => setMe(null)} />
      ) : (
        <AuthScreen onAuthed={setMe} />
      )}
    </div>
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
    <div className="card">
      <h2>{mode === "login" ? "Log in" : "Create your org"}</h2>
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
        <div className="row">
          <button type="submit">{mode === "login" ? "Log in" : "Sign up"}</button>
          <button
            type="button"
            className="ghost"
            onClick={() => setMode(mode === "login" ? "signup" : "login")}
          >
            {mode === "login" ? "Need an account?" : "Have an account?"}
          </button>
        </div>
        {err && <div className="err">{err}</div>}
      </form>
    </div>
  );
}

function Workspace({ me, onLogout }: { me: Auth; onLogout: () => void }) {
  const [spaces, setSpaces] = useState<Space[]>([]);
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
  }, []);

  async function createSpace(e: FormEvent) {
    e.preventDefault();
    setErr(null);
    const { error } = await api.POST("/v1/spaces", {
      body: { slug, name, is_private: false },
    });
    if (error) setErr(msg(error));
    else {
      setSlug("");
      setName("");
      loadSpaces();
    }
  }

  async function logout() {
    await fetch("/v1/auth/logout", { method: "POST", credentials: "include" });
    onLogout();
  }

  if (selected) return <SpaceView space={selected} onBack={() => setSelected(null)} />;

  return (
    <div>
      <p className="muted">
        Signed in · tenant {me.tenant_id.slice(0, 8)}…{" "}
        <button className="ghost" onClick={logout}>
          Log out
        </button>
      </p>
      <h2>Spaces</h2>
      <ul>
        {spaces.map((s) => (
          <li key={s.id} onClick={() => setSelected(s)}>
            {s.name} <span className="muted">/{s.slug}</span>
          </li>
        ))}
        {spaces.length === 0 && <li className="muted">No spaces yet.</li>}
      </ul>
      <form onSubmit={createSpace} className="card">
        <h2>New space</h2>
        <div className="row">
          <div>
            <label>Name</label>
            <input value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div>
            <label>Slug</label>
            <input value={slug} onChange={(e) => setSlug(e.target.value)} />
          </div>
          <button type="submit">Create</button>
        </div>
        {err && <div className="err">{err}</div>}
      </form>
    </div>
  );
}

function SpaceView({ space, onBack }: { space: Space; onBack: () => void }) {
  const [pages, setPages] = useState<Page[]>([]);
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [err, setErr] = useState<string | null>(null);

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
    const { error } = await api.POST("/v1/spaces/{space_id}/pages", {
      params: { path: { space_id: space.id } },
      body: { title, body },
    });
    if (error) setErr(msg(error));
    else {
      setTitle("");
      setBody("");
      loadPages();
    }
  }

  return (
    <div>
      <p>
        <button className="ghost" onClick={onBack}>
          ← Spaces
        </button>
      </p>
      <h1>{space.name}</h1>
      <h2>Pages</h2>
      <ul>
        {pages.map((p) => (
          <li key={p.id}>{p.title}</li>
        ))}
        {pages.length === 0 && <li className="muted">No pages yet.</li>}
      </ul>
      <form onSubmit={createPage} className="card">
        <h2>New page</h2>
        <label>Title</label>
        <input value={title} onChange={(e) => setTitle(e.target.value)} />
        <label>Body (markdown)</label>
        <input value={body} onChange={(e) => setBody(e.target.value)} />
        <button type="submit">Create</button>
        {err && <div className="err">{err}</div>}
      </form>
    </div>
  );
}

function msg(error: unknown): string {
  if (error && typeof error === "object" && "error" in error) {
    return String((error as { error: unknown }).error);
  }
  return "Something went wrong";
}

import createClient from "openapi-fetch";
import type { paths } from "./schema";

// Same-origin in dev via the Vite proxy; the session cookie carries auth.
export const api = createClient<paths>({ credentials: "include" });

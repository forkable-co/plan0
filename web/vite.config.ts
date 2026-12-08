import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// In dev, proxy API calls to the Rust server so the session cookie is
// same-origin. Run the server on :8080 and `pnpm dev` here.
export default defineConfig({
  plugins: [react()],
  server: {
    proxy: {
      "/v1": "http://localhost:8080",
      "/api-docs": "http://localhost:8080",
    },
  },
});

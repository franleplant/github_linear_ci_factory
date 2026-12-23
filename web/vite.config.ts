import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// By name, because browsers only allow passkeys there. Start the server with PUBLIC_URL set to this one's address.
const server = "http://localhost:8080";
export default defineConfig({
  plugins: [react()],
  // The server lets pages load fonts from itself only, so a small one must stay a file too.
  build: { assetsInlineLimit: (file) => (/\.woff2?$/.test(file) ? false : undefined) },
  server: { proxy: { "/api": server, "/mcp": server, "/sign-in": server, "/sign-out": server, "/auth": server, "/files": server, "/raw": server, "/git": server, "/scim": server } },
});

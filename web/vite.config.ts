import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// By name, because browsers only allow passkeys there. Start the server with PUBLIC_URL set to this one's address.
const server = "http://localhost:8080";
export default defineConfig({
  plugins: [react()],
  build: {
    // The server lets pages load fonts from itself only, so a small one must stay a file too.
    assetsInlineLimit: (file) => (/\.woff2?$/.test(file) ? false : undefined),
    // All styles at the start, about 20 kB. One that arrives later holds up a page that is being laid
    // out, and how a page looks must not depend on what was opened before it.
    cssCodeSplit: false,
  },
  server: { proxy: { "/api": server, "/mcp": server, "/sign-in": server, "/sign-out": server, "/auth": server, "/files": server, "/raw": server, "/git": server, "/scim": server } },
});

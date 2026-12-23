import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const server = "http://127.0.0.1:8080";
export default defineConfig({
  plugins: [react()],
  server: { proxy: { "/api": server, "/mcp": server, "/files": server, "/raw": server, "/git": server, "/sign-in": server, "/sign-out": server } },
});

import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const outDir = process.env.OMNICHAT_DIST_DIR || "/tmp/omnichat-dist";

export default defineConfig({
  plugins: [react()],
  server: {
    host: "0.0.0.0",
    port: 5173,
    proxy: {
      "/api": {
        target: "http://127.0.0.1:8098",
        changeOrigin: true,
      },
    },
  },
  build: {
    outDir,
    emptyOutDir: true,
    sourcemap: false,
  },
});

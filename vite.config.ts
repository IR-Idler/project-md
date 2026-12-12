import { defineConfig } from "vite";

// Set by `tauri ios dev --host` so a real iPhone can reach this Mac over Wi-Fi.
const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: { target: "safari15", outDir: "dist" },
});

import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

// The Tauri window loads the dev server on this fixed port (see src-tauri/tauri.conf.json).
const DEV_PORT = 1420;

// Tauri names the system it builds for; without Tauri it is the one this runs on. To design the
// Windows version in a browser on a Mac, set TAURI_ENV_PLATFORM=windows.
const platform = process.env.TAURI_ENV_PLATFORM ?? process.platform;
const isWindows = platform === "windows" || platform === "win32";

export default defineConfig({
  plugins: [svelte()],
  define: { __WINDOWS__: JSON.stringify(isWindows) },
  clearScreen: false,
  server: {
    port: DEV_PORT,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: {
    // The panel runs in macOS's own WebKit, so modern Safari features are available. Windows'
    // WebView2 updates itself and understands them too.
    target: "safari16",
  },
});

import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

// The Tauri window loads the dev server on this fixed port (see src-tauri/tauri.conf.json).
const DEV_PORT = 1420;

// Tauri names the system it builds for; without Tauri it is the one this runs on. To design the
// Windows or Linux version in a browser on a Mac, set TAURI_ENV_PLATFORM=windows or linux.
const SYSTEMS: Record<string, string> = {
  darwin: "macos",
  win32: "windows",
  windows: "windows",
  linux: "linux",
};
const system = SYSTEMS[process.env.TAURI_ENV_PLATFORM ?? process.platform] ?? "linux";

export default defineConfig({
  plugins: [svelte()],
  define: { __SYSTEM__: JSON.stringify(system) },
  clearScreen: false,
  server: {
    port: DEV_PORT,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: {
    // The panel runs in macOS's own WebKit, so modern Safari features are available. Windows'
    // WebView2 updates itself and understands them too, and so does Linux's WebKitGTK.
    target: "safari16",
  },
});

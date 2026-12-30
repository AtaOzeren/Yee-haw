/** What differs between the systems the app is built for; vite.config.ts decides which one. */

/** On macOS the app draws the strip behind the window buttons; the others have a title bar. */
export const drawsTitleBar = __SYSTEM__ === "macos";

/** On Windows Yee-haw finds Claude's data through the desktop app, so Claude Code alone is not enough. */
export const claudeNeedsDesktop = __SYSTEM__ === "windows";

export const trashName = __SYSTEM__ === "windows" ? "Recycle Bin" : "Trash";

export const trayName = __SYSTEM__ === "macos" ? "menu bar" : "system tray";

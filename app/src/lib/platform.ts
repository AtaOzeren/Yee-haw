/** What differs between the systems the app is built for; vite.config.ts decides which one. */

/** On macOS the app draws the strip behind the window buttons; Windows has its own title bar. */
export const drawsTitleBar = !__WINDOWS__;

export const trashName = __WINDOWS__ ? "Recycle Bin" : "Trash";

export const trayName = __WINDOWS__ ? "system tray" : "menu bar";

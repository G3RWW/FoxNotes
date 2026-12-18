import { render } from "@solidjs/web";
import "./app.css";
import { App } from "./App";
import { applyTheme, savedTheme } from "./theme";

const root = document.getElementById("root");
if (!root) throw new Error("FoxNotes: #root is missing from index.html");

// Before the first paint, so the chosen look never flashes the default one.
applyTheme(savedTheme());
render(() => <App />, root);

// The window starts hidden (tauri.conf.json) and is shown after the first paint, so it never flashes white.
// Outside Tauri (plain `vite` in a browser) there is no window to show.
if ("__TAURI_INTERNALS__" in window) {
  requestAnimationFrame(() =>
    requestAnimationFrame(async () => {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      await getCurrentWindow().show();
    }),
  );
}

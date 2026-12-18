import { createSignal, For } from "solid-js";
import { applyTheme, savedTheme, type ThemeId, themes } from "../theme";

// Settings, first part: the look (DESIGN.md themes). Applies at once and is kept on this device.
export function Settings() {
  const [theme, setTheme] = createSignal(savedTheme());
  const pick = (id: ThemeId) => {
    applyTheme(id);
    setTheme(id);
  };

  return (
    <section class="article journal" aria-label="Settings">
      <h1 class="note-title journal-title">Settings</h1>
      <fieldset class="settings-group">
        <legend class="meta accent">Look</legend>
        <For each={Object.entries(themes) as [ThemeId, (typeof themes)[ThemeId]][]}>
          {([id, look]) => (
            <label class="theme-option">
              <input type="radio" name="theme" checked={theme() === id} onChange={() => pick(id)} />
              <span
                class="theme-swatch"
                style={{ background: look.tokens.bg, "border-color": look.tokens.border }}
              >
                <span style={{ background: look.tokens.accent }} />
              </span>
              {look.name}
            </label>
          )}
        </For>
      </fieldset>
    </section>
  );
}

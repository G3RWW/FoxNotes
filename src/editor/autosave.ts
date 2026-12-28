// Saves a note shortly after typing stops, and at once when asked (switching notes, closing).
// Kept apart from CodeMirror so it can be tested on its own.

export type Autosave = {
  /** The text changed; save it after `delayMs` of quiet. */
  changed(text: string): void;
  /** Save now if anything is waiting. Resolves to false if the save failed. */
  flush(): Promise<boolean>;
  /** True while typing waits to be saved or a save is running. */
  busy(): boolean;
};

export function createAutosave(
  save: (text: string) => Promise<void>,
  delayMs = 500,
  onError: (e: unknown) => void = () => {},
): Autosave {
  let pending: string | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let saving = 0;

  async function flush() {
    clearTimeout(timer);
    if (pending === null) return true;
    const text = pending;
    pending = null;
    saving++;
    try {
      await save(text);
      return true;
    } catch (e) {
      // Keep the text so the next change or flush tries again; never drop typing.
      pending ??= text;
      onError(e);
      return false;
    } finally {
      saving--;
    }
  }

  return {
    changed(text) {
      pending = text;
      clearTimeout(timer);
      timer = setTimeout(flush, delayMs);
    },
    flush,
    busy: () => pending !== null || saving > 0,
  };
}

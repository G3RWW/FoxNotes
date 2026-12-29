import { createEffect, createSignal, For, flush, onSettled, Show } from "solid-js";
import {
  addOldDates,
  type DateNames,
  dateNames,
  oldDatesAdded,
  previewOldDates,
  recordDates,
  setDateName,
  setRecordDates,
  undoOldDates,
} from "../vault";
import { addedLines, addedText, notesText, previewLines, removedLines, toAdd } from "./oldDates";

type ChangeNotes = <T>(work: () => Promise<T>) => Promise<T>;

// Settings, "Dates": whether Rust writes a note's dates in its properties, under which names, and
// the dates of old notes. Kept on this PC, like the vault's place.
export function Dates(props: { vault: string | undefined; changeNotes: ChangeNotes }) {
  // Null until the setting is read.
  const [on, setOn] = createSignal<boolean | null>(null);
  const [names, setNames] = createSignal<DateNames | null>(null);
  const [error, setError] = createSignal("");

  onSettled(() => {
    const failed = (e: unknown) => setError(`Couldn't read this setting: ${e}`);
    recordDates().then(setOn, failed);
    dateNames().then(setNames, failed);
  });

  async function change(box: HTMLInputElement) {
    const wanted = box.checked;
    setError("");
    try {
      await setRecordDates(wanted);
      setOn(wanted);
    } catch (e) {
      box.checked = !wanted;
      setError(`Couldn't change this setting: ${e}`);
    }
  }

  function renamed(names: DateNames) {
    setNames(names);
    dropPreview();
  }

  return (
    <fieldset class="settings-group">
      <legend class="meta accent">Dates</legend>
      <label class="theme-option">
        <input
          type="checkbox"
          role="switch"
          aria-describedby="dates-about"
          checked={on() === true}
          aria-checked={on() ? "true" : "false"}
          disabled={on() === null}
          onChange={(e) => change(e.currentTarget)}
        />
        Record dates in notes
      </label>
      <p id="dates-about" class="settings-about">
        Writes when a note was created and last edited in its properties.
      </p>
      <Show when={error()}>
        <p role="alert" class="error">
          {error()}
        </p>
      </Show>
      <Show when={names()}>
        {(names) => (
          <>
            <div class="settings-names">
              <DateName which="created" label="Created" names={names()} onSaved={renamed} />
              <DateName which="updated" label="Last edited" names={names()} onSaved={renamed} />
            </div>
            <p id="names-about" class="settings-about">
              Notes that already use another common name keep it.
            </p>
          </>
        )}
      </Show>
      <Show when={props.vault}>
        {(vault) => <OldNotes vault={vault()} changeNotes={props.changeNotes} />}
      </Show>
    </fieldset>
  );
}

// The name of one date property. Saved on Enter or when the field is left.
function DateName(props: {
  which: "created" | "updated";
  label: string;
  names: DateNames;
  onSaved: (names: DateNames) => void;
}) {
  const [error, setError] = createSignal("");
  // What is being saved: leaving the field after Enter must not send it again.
  let sent: string | null = null;

  async function save(field: HTMLInputElement) {
    const name = field.value;
    if (name === (sent ?? props.names[props.which])) return;
    sent = name;
    try {
      const names = await setDateName(props.which, name);
      props.onSaved(names);
      done(names[props.which]);
    } catch (e) {
      const old = props.names[props.which];
      done(old, `${e} The name is still "${old}".`);
    }

    function done(now: string, problem = "") {
      // Something else was sent in the meantime, and that has its own answer.
      if (sent !== name) return;
      sent = null;
      setError(problem);
      flush();
      if (field.value === name) field.value = now;
    }
  }

  return (
    <div class="settings-name">
      <label for={`date-name-${props.which}`}>{props.label}</label>
      <input
        id={`date-name-${props.which}`}
        class="settings-field"
        value={props.names[props.which]}
        autocomplete="off"
        spellcheck={false}
        aria-invalid={error() ? "true" : undefined}
        aria-describedby={error() ? `date-name-${props.which}-error names-about` : "names-about"}
        onChange={(e) => save(e.currentTarget)}
        onKeyDown={(e) => {
          if (e.key === "Enter") save(e.currentTarget);
        }}
      />
      <Show when={error()}>
        <p id={`date-name-${props.which}-error`} role="alert" class="error">
          {error()}
        </p>
      </Show>
    </div>
  );
}

type Stage = {
  vault: string;
  name: "idle" | "busy" | "preview";
  lines: string[];
  /** How many notes get a date; only in a preview. */
  add: number;
  /** How many notes Undo is for; null when there is nothing to undo. */
  undo: number | null;
  error: string;
};

const idle = (vault: string): Stage => ({
  vault,
  name: "idle",
  lines: [],
  add: 0,
  undo: null,
  error: "",
});

// Outside the component: adding goes on when Settings is closed, and shows when it opens again.
const [stage, setStage] = createSignal<Stage>(idle(""));
// A plain flag too: a second press can arrive before the signal updates.
let busy = false;

const undoOf = (vault: string) => oldDatesAdded(vault).catch(() => null);

/** The preview counted with other names. */
function dropPreview() {
  setStage((s) => (s.name === "preview" ? { ...s, name: "idle", lines: [] } : s));
}

/** Show `label` while `work` runs, and then what it returns. */
async function run(
  vault: string,
  label: string,
  failure: string,
  work: () => Promise<Partial<Stage>>,
) {
  if (busy) return;
  busy = true;
  setStage({ ...idle(vault), name: "busy", lines: [label] });
  const next = await work().catch((e) => ({
    error: `${failure}: ${e instanceof Error ? e.message : e}`,
  }));
  const undo = await undoOf(vault);
  busy = false;
  setStage({ ...idle(vault), undo, ...next });
}

// Dates for notes that have none, from the times of their files. Rust counts first; only "Add to
// 142 notes" writes.
function OldNotes(props: { vault: string; changeNotes: ChangeNotes }) {
  let status: HTMLDivElement | undefined;
  let start: HTMLButtonElement | undefined;

  // The first time, and when another vault was opened, but never while one is at work.
  createEffect(
    () => (stage().name !== "busy" && stage().vault !== props.vault ? props.vault : null),
    (vault) => {
      if (vault === null) return;
      setStage(idle(vault));
      undoOf(vault).then((undo) => {
        setStage((s) => (s.vault === vault && s.name !== "busy" ? { ...s, undo } : s));
      });
    },
  );

  // The pressed button goes away, which would drop the focus. The result comes in the same place.
  const press = (
    label: string,
    failure: string,
    work: (vault: string, changeNotes: ChangeNotes) => Promise<Partial<Stage>>,
  ) => {
    const { vault, changeNotes } = props;
    status?.focus();
    run(vault, label, failure, () => work(vault, changeNotes));
  };

  const count = () =>
    press("Counting notes…", "Couldn't count the notes", async (vault) => {
      const found = await previewOldDates(vault);
      const add = toAdd(found);
      return { name: add ? "preview" : "idle", add, lines: previewLines(found) };
    });

  const add = () =>
    press("Adding dates…", "Couldn't add dates", async (vault, changeNotes) => ({
      lines: addedLines(await changeNotes(() => addOldDates(vault))),
    }));

  const undo = () =>
    press("Removing dates…", "Couldn't remove the dates", async (vault, changeNotes) => ({
      lines: removedLines(await changeNotes(() => undoOldDates(vault))),
    }));

  function cancel() {
    dropPreview();
    flush();
    start?.focus();
  }

  return (
    <div class="settings-old">
      <Show when={stage().name === "idle"}>
        <button type="button" class="primary-button" ref={start} onClick={count}>
          Add dates to old notes
        </button>
      </Show>
      <div ref={status} role="status" tabindex={-1} class="settings-status">
        <For each={stage().lines}>{(line) => <p>{line}</p>}</For>
        <Show when={stage().name === "preview"}>
          <p>
            The dates come from the files. Sync tools and copying can change those, so some may be
            wrong.
          </p>
        </Show>
        <Show when={stage().name === "idle" && stage().undo}>{(n) => <p>{addedText(n())}</p>}</Show>
      </div>
      <Show when={stage().name === "preview"}>
        <div class="settings-buttons">
          <button type="button" class="primary-button" onClick={add}>
            Add to {notesText(stage().add)}
          </button>
          <button type="button" class="bar-button" onClick={cancel}>
            Cancel
          </button>
        </div>
      </Show>
      <Show when={stage().name === "idle" && stage().undo}>
        <button type="button" class="bar-button accent" onClick={undo}>
          Undo
        </button>
      </Show>
      <Show when={stage().error}>
        <p role="alert" class="error">
          {stage().error}
        </p>
      </Show>
    </div>
  );
}

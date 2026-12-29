// The quiet line of dates under a note's title, and the Note info it opens.
import { onCleanup, Show } from "solid-js";
import { aboutNote, dateLine, fullDate, fullDateLine, type NoteDates } from "./noteDates";

export function NoteDatesLine(props: {
  dates: NoteDates;
  now: Date;
  open: boolean;
  counts: { words: number; links: number } | null;
  linkedFrom: number;
  path: string;
  onOpen: (open: boolean) => void;
}) {
  let button!: HTMLButtonElement;
  let panel: HTMLDivElement | undefined;

  // Also with the focus nowhere, as after selecting the path; never from the editor or a pop-up.
  const onKey = (e: KeyboardEvent) => {
    const at = e.target as Node;
    const here = at === document.body || at === button || panel?.contains(at);
    if (e.key !== "Escape" || !props.open || !here) return;
    props.onOpen(false);
    button.focus();
  };
  document.addEventListener("keydown", onKey);
  onCleanup(() => document.removeEventListener("keydown", onKey));

  return (
    <>
      <button
        type="button"
        ref={button}
        class="meta note-dates"
        aria-expanded={props.open ? "true" : "false"}
        title={fullDateLine(props.dates)}
        onClick={() => props.onOpen(!props.open)}
      >
        {dateLine(props.dates, props.now)}
      </button>
      <Show when={props.open}>
        <div class="note-info" ref={(el) => (panel = el)}>
          <dl>
            <Show when={props.dates.created}>
              {(created) => (
                <>
                  <dt class="meta">Created</dt>
                  <dd>{fullDate(created())}</dd>
                </>
              )}
            </Show>
            <Show when={props.dates.edited}>
              {(edited) => (
                <>
                  <dt class="meta">Edited</dt>
                  <dd>{fullDate(edited())}</dd>
                </>
              )}
            </Show>
            <dt class="meta">Words</dt>
            <dd>{props.counts?.words}</dd>
            <dt class="meta">Links</dt>
            <dd>{props.counts?.links}</dd>
            <dt class="meta">Linked from</dt>
            <dd>{props.linkedFrom}</dd>
            <dt class="meta">File</dt>
            <dd class="note-path">{props.path}</dd>
          </dl>
          <Show when={aboutNote(props.dates)}>{(why) => <p>{why()}</p>}</Show>
        </div>
      </Show>
    </>
  );
}

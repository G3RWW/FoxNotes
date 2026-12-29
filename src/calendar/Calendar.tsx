import { createEffect, createMemo, createSignal, For, flush, onSettled, Show } from "solid-js";
import { dailyEntries, dayName } from "../journal/entries";
import { monthGrid } from "../table/rows";
import type { CalendarEvent, CalendarEvents, CalendarFile, NoteEntry } from "../vault";
import {
  type AllProperties,
  dayDate,
  dayLabel,
  eventsByDay,
  firstRows,
  meetingNoteOf,
  meetingNotes,
  moveDay,
  moveMonth,
  notesByDay,
  timeText,
} from "./days";

const monthTitle = new Intl.DateTimeFormat(undefined, { month: "long", year: "numeric" });
const weekday = new Intl.DateTimeFormat(undefined, { weekday: "short" });
const fullDate = new Intl.DateTimeFormat(undefined, {
  weekday: "long",
  day: "numeric",
  month: "long",
  year: "numeric",
});

/** What the calendar files gave for the grid that starts on `from`. */
type Loaded = {
  from: string;
  files: CalendarFile[];
  days: ReturnType<typeof eventsByDay>;
  cut: boolean;
};

// The Calendar: a month with the daily notes and the events of the added `.ics` files, which are
// only read. Text from those files is shown as text, never as HTML.
export function Calendar(props: {
  notes: NoteEntry[];
  properties: () => Promise<AllProperties>;
  /** The names a note can have for its creation date, in lower case; the first it has counts. */
  createdNames: () => Promise<string[]>;
  onOpen: (path: string) => void;
  /** Open the daily note for a day that has none yet; typing creates it. */
  onWrite: (day: string) => void;
  /** Calendar files, where the app can read them. */
  files:
    | {
        list: () => Promise<CalendarFile[]>;
        events: (from: string, to: string) => Promise<CalendarEvents>;
        /** Ask for a file; false when cancelled. */
        add: () => Promise<boolean>;
        remove: (path: string) => Promise<void>;
        /** Create the note of an event and open it. */
        meet: (event: CalendarEvent) => Promise<void>;
      }
    | undefined;
}) {
  const [today, setToday] = createSignal(dayName(new Date()));
  // The month shown is always the selected day's.
  const [selected, setSelected] = createSignal(dayName(new Date()));
  const [loaded, setLoaded] = createSignal<Loaded | null>(null);
  const [failed, setFailed] = createSignal("");
  const [status, setStatus] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const month = createMemo(() => selected().slice(0, 7));
  const gridOf = (day: string) => monthGrid(+day.slice(0, 4), +day.slice(5, 7) - 1);
  const grid = createMemo(() => gridOf(`${month()}-01`));
  // Newest first, so of two notes for one day the last one set, the first in the list, wins.
  const journal = createMemo(
    () =>
      new Map(
        dailyEntries(props.notes)
          .reverse()
          .map((e) => [e.name, e.path]),
      ),
  );
  // Worked out once each time the notes change; a day only looks up its own.
  const [properties, setProperties] = createSignal<AllProperties | null>(null);
  const [createdNames, setCreatedNames] = createSignal<string[]>([]);
  const byDay = createMemo(() => {
    const all = properties();
    return all && notesByDay(props.notes, all, journal(), createdNames());
  });
  const meetings = createMemo(() => meetingNotes(properties() ?? []));
  let latestNotes = 0;
  createEffect(
    () => props.notes,
    () => {
      latestNotes++;
      const request = latestNotes;
      Promise.all([props.properties(), props.createdNames()])
        .then(([all, names]) => {
          if (request !== latestNotes) return;
          setCreatedNames(names);
          setProperties(all);
        })
        .catch((e) => {
          if (request !== latestNotes) return;
          setProperties((before) => before ?? []);
          setFailed(`Couldn't read the notes' properties: ${e}`);
        });
    },
  );
  const [openEvent, setOpenEvent] = createSignal<CalendarEvent | null>(null);
  const eventsOn = (day: string) => loaded()?.days.get(day) ?? [];
  let gridHost: HTMLDivElement | undefined;
  let addButton: HTMLButtonElement | undefined;

  let latest = 0;
  async function load(day: string) {
    const files = props.files;
    if (!files) return;
    latest++;
    const request = latest;
    const days = gridOf(day);
    try {
      const [list, found] = await Promise.all([files.list(), files.events(days[0], days[41])]);
      // A late answer for another month must not replace a newer one.
      if (request !== latest) return;
      setFailed("");
      setLoaded({
        from: days[0],
        files: list,
        days: eventsByDay(found.events, days),
        cut: found.cut,
      });
    } catch (e) {
      if (request === latest) setFailed(`Couldn't show the calendar files: ${e}`);
    }
  }
  onSettled(() => {
    load(selected());
  });

  function select(day: string) {
    const sameMonth = day.slice(0, 7) === month();
    if (day !== selected()) setOpenEvent(null);
    setSelected(day);
    if (!sameMonth) load(day);
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
    const day = moveDay(selected(), e.key);
    if (!day) return;
    e.preventDefault();
    select(day);
    flush();
    gridHost?.querySelector<HTMLElement>('[aria-pressed="true"]')?.focus();
  }

  async function change(work: () => Promise<string>) {
    setBusy(true);
    setFailed("");
    setStatus("");
    try {
      setStatus(await work());
      await load(selected());
    } catch (e) {
      setFailed(String(e));
    }
    setBusy(false);
    // The pressed button may be gone or was off, which would drop the focus.
    flush();
    addButton?.focus();
  }
  const add = () => change(async () => ((await props.files?.add()) ? "Calendar file added." : ""));
  const remove = (file: CalendarFile) =>
    change(async () => {
      await props.files?.remove(file.path);
      return `${file.name} is off the list. The file itself stays.`;
    });

  let making = false;
  async function meet(event: CalendarEvent) {
    if (making) return;
    making = true;
    setFailed("");
    try {
      await props.files?.meet(event);
    } catch (e) {
      setFailed(`Couldn't make the note: ${e}`);
    }
    making = false;
  }

  const noteList = (title: string, list: "created" | "edited") => {
    const rows = createMemo(() => firstRows(byDay()?.get(selected())?.[list] ?? []));
    return (
      <Show when={rows().shown.length}>
        <h3 class="meta">{title}</h3>
        <ul class="month-notes">
          {/* Paths, so that a row stays the same element when the notes are listed again. */}
          <For each={rows().shown.map((note) => note.path)}>
            {(path) => (
              <li>
                <button
                  type="button"
                  class="month-row"
                  title={path}
                  onClick={() => props.onOpen(path)}
                >
                  {noteName(path)}
                </button>
              </li>
            )}
          </For>
        </ul>
        <Show when={rows().more}>
          <p class="month-note">+{rows().more} more</p>
        </Show>
      </Show>
    );
  };

  const eventNote = (event: CalendarEvent) => (
    <div class="month-event-note">
      <Show
        when={meetingNoteOf(meetings(), event)}
        fallback={
          <>
            <button type="button" class="primary-button" onClick={() => meet(event)}>
              Meeting note
            </button>
            <p class="month-note">
              Creates a note with this event's title and time. The event itself is not changed.
            </p>
          </>
        }
      >
        {(path) => (
          <button type="button" class="month-journal" onClick={() => props.onOpen(path())}>
            <span class="meta">Note</span>
            <span>{noteName(path())}</span>
          </button>
        )}
      </Show>
    </div>
  );

  const addFile = () => (
    <button type="button" class="primary-button" ref={addButton} disabled={busy()} onClick={add}>
      Add calendar file
    </button>
  );

  return (
    <section class="article journal month-screen" aria-label="Calendar">
      <div class="month-head">
        <h1 class="note-title journal-title">Calendar</h1>
        <div class="month-buttons">
          <h2 class="meta accent" aria-live="polite">
            {monthTitle.format(dayDate(`${month()}-01`))}
          </h2>
          <button
            type="button"
            class="bar-button month-button"
            aria-label="Previous month"
            onClick={() => select(moveMonth(selected(), -1))}
          >
            ‹
          </button>
          <button
            type="button"
            class="bar-button month-button"
            onClick={() => {
              setToday(dayName(new Date()));
              select(dayName(new Date()));
            }}
          >
            Today
          </button>
          <button
            type="button"
            class="bar-button month-button"
            aria-label="Next month"
            onClick={() => select(moveMonth(selected(), 1))}
          >
            ›
          </button>
        </div>
      </div>
      <div class="month-columns">
        <div>
          <div class="month-grid meta" aria-hidden="true">
            <For each={grid().slice(0, 7)}>
              {(day) => <span class="month-weekday">{weekday.format(dayDate(day))}</span>}
            </For>
          </div>
          {/* biome-ignore lint/a11y/useSemanticElements: a fieldset can't be laid out as a grid of days */}
          <div
            class="month-grid"
            role="group"
            aria-label="Days"
            ref={gridHost}
            onKeyDown={onKeyDown}
          >
            <For each={grid()}>
              {(day) => (
                <button
                  type="button"
                  class={{ "month-day": true, "month-other": day.slice(0, 7) !== month() }}
                  aria-label={dayLabel(day, journal().has(day), eventsOn(day).length)}
                  aria-current={day === today() ? "date" : undefined}
                  aria-pressed={day === selected() ? "true" : "false"}
                  tabindex={day === selected() ? 0 : -1}
                  onClick={() => select(day)}
                >
                  <span class="month-day-head">
                    <span class="month-number">{+day.slice(8)}</span>
                    <Show when={journal().has(day)}>
                      <span class="month-dot" />
                    </Show>
                  </span>
                  <Show when={eventsOn(day)[0]}>
                    {(first) => <span class="month-chip">{first().title || "No title"}</span>}
                  </Show>
                  <Show when={eventsOn(day).length > 1}>
                    <span class="month-more">
                      +{eventsOn(day).length - 1}
                      <span class="month-more-word"> more</span>
                    </span>
                  </Show>
                </button>
              )}
            </For>
          </div>
        </div>
        <section class="month-panel" aria-label="Day">
          <span class="meta accent">{selected() === today() ? "Today" : "Selected day"}</span>
          <h2>{fullDate.format(dayDate(selected()))}</h2>
          <button
            type="button"
            class="month-journal"
            onClick={() => {
              const path = journal().get(selected());
              if (path) props.onOpen(path);
              else props.onWrite(selected());
            }}
          >
            <span class="meta">Journal</span>
            <span>
              {journal().has(selected()) ? "Open the daily note" : "Write about this day"}
            </span>
          </button>
          {noteList("Created this day", "created")}
          {noteList("Last edited this day", "edited")}
          <Show when={loaded()}>
            {(shown) => (
              <Show
                when={shown().files.length}
                fallback={
                  <div class="month-no-files">
                    <p>
                      Show events from a calendar file (.ics). Most calendar apps can export one.
                    </p>
                    {addFile()}
                  </div>
                }
              >
                <h3 class="meta">Events · read only</h3>
                <Show when={shown().from === grid()[0]}>
                  <Show
                    when={eventsOn(selected()).length}
                    fallback={<p class="month-note">No events on this day.</p>}
                  >
                    <ul class="month-events">
                      <For each={eventsOn(selected())}>
                        {(event) => (
                          <li>
                            <button
                              type="button"
                              class="month-row"
                              aria-expanded={openEvent() === event ? "true" : "false"}
                              onClick={() => setOpenEvent((now) => (now === event ? null : event))}
                            >
                              <span class="meta">{timeText(event, selected())}</span>
                              <span>{event.title || "No title"}</span>
                              <span class="month-note">{event.calendar}</span>
                            </button>
                            <Show when={openEvent() === event && properties()}>
                              {eventNote(event)}
                            </Show>
                          </li>
                        )}
                      </For>
                    </ul>
                  </Show>
                  <Show when={shown().cut}>
                    <p class="month-note">There are too many events to show them all.</p>
                  </Show>
                </Show>
                <h3 class="meta">Calendar files</h3>
                <ul class="month-files">
                  <For each={shown().files}>
                    {(file) => (
                      <li>
                        <span class="month-file-name" title={file.path}>
                          {file.name}
                        </span>
                        <button
                          type="button"
                          class="bar-button accent"
                          aria-label={`Remove ${file.name} from the list`}
                          disabled={busy()}
                          onClick={() => remove(file)}
                        >
                          Remove
                        </button>
                        <Show when={file.problem ?? skippedText(file.skipped)}>
                          {(problem) => <span class="month-problem">{problem()}</span>}
                        </Show>
                      </li>
                    )}
                  </For>
                </ul>
                <p class="month-note">
                  Shows what was in the file when it was exported. Remove only takes it off this
                  list. The file itself stays.
                </p>
                {addFile()}
              </Show>
            )}
          </Show>
          <p role="status" class="month-note">
            {status()}
          </p>
          <Show when={failed()}>
            <p role="alert" class="error">
              {failed()}
            </p>
          </Show>
        </section>
      </div>
    </section>
  );
}

const noteName = (path: string) => path.slice(path.lastIndexOf("/") + 1).replace(/\.md$/i, "");

const skippedText = (skipped: number) =>
  skipped && (skipped === 1 ? "1 event couldn't be read." : `${skipped} events couldn't be read.`);

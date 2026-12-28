import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createAutosave } from "./autosave";

describe("autosave", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("saves the last text once typing stops", async () => {
    const save = vi.fn(async () => {});
    const autosave = createAutosave(save, 500);
    autosave.changed("a");
    autosave.changed("ab");
    await vi.advanceTimersByTimeAsync(499);
    expect(save).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(save).toHaveBeenCalledExactlyOnceWith("ab");
  });

  it("is busy while text waits or a save runs", async () => {
    let finish = () => {};
    const save = vi.fn(
      () =>
        new Promise<void>((r) => {
          finish = r;
        }),
    );
    const autosave = createAutosave(save, 500);
    expect(autosave.busy()).toBe(false);
    autosave.changed("a");
    expect(autosave.busy()).toBe(true);
    const done = autosave.flush();
    expect(autosave.busy()).toBe(true);
    finish();
    await done;
    expect(autosave.busy()).toBe(false);
  });

  it("flush saves at once and only once", async () => {
    const save = vi.fn(async () => {});
    const autosave = createAutosave(save, 500);
    autosave.changed("x");
    await autosave.flush();
    await vi.advanceTimersByTimeAsync(1000);
    expect(save).toHaveBeenCalledExactlyOnceWith("x");
  });

  it("keeps the text after a failed save and retries on flush", async () => {
    const save = vi.fn().mockRejectedValueOnce(new Error("disk full")).mockResolvedValue(undefined);
    const onError = vi.fn();
    const autosave = createAutosave(save, 500, onError);
    autosave.changed("keep me");
    expect(await autosave.flush()).toBe(false);
    expect(onError).toHaveBeenCalledOnce();
    expect(await autosave.flush()).toBe(true);
    expect(save).toHaveBeenLastCalledWith("keep me");
    expect(save).toHaveBeenCalledTimes(2);
  });
});

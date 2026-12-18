import { createSignal, onCleanup, onSettled, Show } from "solid-js";

// A gallery card's cover image, read from the vault when the card is shown.
export function Cover(props: {
  path: string | null;
  read: (path: string) => Promise<ArrayBuffer>;
}) {
  const [url, setUrl] = createSignal("");
  onSettled(() => {
    const path = props.path;
    if (!path) return;
    props
      .read(path)
      .then((bytes) => setUrl(URL.createObjectURL(new Blob([bytes]))))
      .catch(() => setUrl(""));
  });
  onCleanup(() => {
    if (url()) URL.revokeObjectURL(url());
  });
  return (
    <Show when={url()} fallback={<div class="gallery-cover gallery-cover-empty" />}>
      <img class="gallery-cover" src={url()} alt="" loading="lazy" />
    </Show>
  );
}

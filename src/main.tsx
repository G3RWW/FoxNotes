import { render } from "@solidjs/web";
import { App } from "./App";
import { natureFoxDark, tokensToCss } from "./theme";

const root = document.getElementById("root");
if (!root) throw new Error("FoxNotes: #root is missing from index.html");

document.documentElement.style.cssText = tokensToCss(natureFoxDark);
render(() => <App />, root);

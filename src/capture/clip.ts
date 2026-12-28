import type { Clip } from "../vault";

/** `draft` with the clipped page after it: a link, then the selected text as a quote. */
export function withClip(draft: string, clip: Clip) {
  const title = (clip.title.trim() || new URL(clip.url).hostname).replace(/[[\]\\]/g, "\\$&");
  // These would end the link early; a backtick could start code that swallows its end.
  const url = clip.url.replace(
    /[ ()<>\\`]/g,
    (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`,
  );
  const parts = [`[${title}](${url})`];
  if (draft.trim()) parts.unshift(draft.trimEnd());
  if (clip.text.trim()) parts.push(clip.text.replace(/^/gm, "> "));
  return parts.join("\n\n");
}

/** Browsers on Windows drop a link to a program when it is longer than 2,048 characters. */
const MAX_LINK = 2000;

/** The bookmark's address. It runs on the page being clipped and opens a `foxnotes://` link
 * (read by src-tauri/src/clip.rs). The selected text is shortened to fit, then the title.
 *
 * Browsers decode `%` in a `javascript:` address before running it, so the code holds none. */
export function bookmarkCode() {
  return [
    "javascript:(()=>{",
    "const e=encodeURIComponent;",
    // `s` encoded in at most `n` characters, cut between whole characters. Half an emoji (\p{Cs})
    // can't be encoded, so it is dropped.
    'const fit=(s,n)=>{s=s.trim().slice(0,2000).replace(/\\p{Cs}/gu,"");',
    'let o=e(s);if(o.length<=n)return o;const d=e("\\u2026");o="";',
    "for(const c of s){const x=e(c);if(o.length+x.length+d.length>n)break;o+=x}",
    "return o&&o+d};",
    'const a="foxnotes://clip?url="+e(location.href)+"&title=",b="&text=";',
    `const n=${MAX_LINK}-a.length-b.length;`,
    'if(n<0){alert("This page has too long an address to clip.");return}',
    "const t=fit(document.title,n);",
    "location.href=a+t+b+fit(String(getSelection()),n-t.length)",
    "})()",
  ].join("");
}

/** Clipboard text with the line breaks a text box uses, so the cursor lands right after it. */
export const plainLines = (text: string) => text.replace(/\r\n?/g, "\n");

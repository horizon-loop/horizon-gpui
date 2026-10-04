// Stream text into the page.
export function useStream(opts) {
  const { text, enabled = true, charsPerTick = 2 } = opts;
  let n = 0;
  const id = setInterval(() => {
    n = Math.min(text.length, n + charsPerTick);
    if (n >= text.length) { clearInterval(id); delete opts.timer; }
  }, 16);
  return typeof id === "number" ? id : null;
}
/** doc */
const re = `template ${text}`, hex = 0xFF, big = 12e-3;

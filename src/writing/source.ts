// CodeMirror uses LF offsets. Apply edits to the original string so untouched
// lines keep their original terminators, even in a mixed-ending Markdown file.
export function applySourceChanges(
  source: string,
  edits: { from: number; to: number; text: string }[],
) {
  const endings = source.match(/\r\n|\r|\n/);
  const separator = endings?.[0] ?? "\n";
  if (!source.includes("\r")) {
    let updated = source;
    for (const { from, to, text } of edits.slice().reverse())
      updated = updated.slice(0, from) + text + updated.slice(to);
    return updated;
  }
  let raw = 0,
    logical = 0,
    output = "";
  function advance(position: number) {
    while (logical < position && raw < source.length) {
      if (source[raw] === "\r" && source[raw + 1] === "\n") raw++;
      raw++;
      logical++;
    }
    return raw;
  }
  for (const edit of edits) {
    const start = raw;
    output +=
      source.slice(start, advance(edit.from)) +
      edit.text.replace(/\n/g, separator);
    advance(edit.to);
  }
  return output + source.slice(raw);
}

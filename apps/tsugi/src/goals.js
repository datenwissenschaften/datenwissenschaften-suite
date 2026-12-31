// The goals of a quest: the task lines of its notes, such as "- [ ] call them".

const TASK = /^(\s*[-*] \[)([ xX])(\] +)(\S.*)$/;

/** [{ line, done, text }], by the number of the line in the notes. */
export const goals = (notes) =>
  notes.split('\n').flatMap((text, line) => {
    const task = TASK.exec(text);
    return task ? [{ line, done: task[2] !== ' ', text: task[4].trim() }] : [];
  });

/** The notes with that goal turned over. */
export const toggle = (notes, line) =>
  notes
    .split('\n')
    .map((text, i) => (i === line ? text.replace(TASK, (_, start, done, end, words) => start + (done === ' ' ? 'x' : ' ') + end + words) : text))
    .join('\n');

/** The notes with one more goal: after the last one, or before everything else. */
export function add(notes, text) {
  const goal = `- [ ] ${text.trim()}`;
  const last = goals(notes).at(-1);
  if (!last) return notes.trim() ? `${goal}\n\n${notes}` : goal;
  return notes.split('\n').toSpliced(last.line + 1, 0, goal).join('\n');
}

// Two people changed the same todo: both changes are kept where they touch different fields.

/** What only one side changed is taken from that side; `clash` names what both changed, where mine stays in `todo`. */
export function merge(base, mine, theirs) {
  const todo = { ...theirs };
  const clash = [];
  for (const key of Object.keys({ ...base, ...mine })) {
    if ((mine[key] ?? '') === (base[key] ?? '')) continue;
    if ((theirs[key] ?? '') !== (base[key] ?? '') && (theirs[key] ?? '') !== (mine[key] ?? '')) clash.push(key);
    if (mine[key] === undefined) delete todo[key];
    else todo[key] = mine[key];
  }
  return { todo, clash };
}

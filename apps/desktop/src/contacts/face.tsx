/** The letters that stand for a contact. Griddo does not show the photos. */
export function Face({ name }: { name: string }) {
  const firsts = name.split(/\s+/).flatMap((word) => word.match(/\p{L}/u) ?? []);
  const letters = [...firsts.slice(0, 1), ...firsts.slice(1).slice(-1)].join('') || '?';
  return <span className="face" aria-hidden="true">{letters.toUpperCase()}</span>;
}

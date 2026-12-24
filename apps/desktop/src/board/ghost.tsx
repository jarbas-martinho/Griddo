import { useLayoutEffect } from 'react';
import { find } from '../state/layout';
import { useApp } from '../state/store';
import { placeGhost } from './drag';
import { Face } from './face';

/** How many of the carried things show, one over the other. */
const MOST = 3;
const APART = 7;

/** What is being carried, under the pointer. */
export function Ghost() {
  const drag = useApp(({ board }) => board.drag);
  const layout = useApp(({ home }) => home?.draft.layout);
  useLayoutEffect(placeGhost);
  if (!drag || !layout) return null;
  const { keys, unit, width, height } = drag;
  return (
    <div id="ghost" style={{ '--u': `${unit}px` }} aria-hidden="true">
      {keys.slice(0, MOST).map((key, index) => ({ key, index })).reverse().map(({ key, index }) => {
        const found = find(layout, key);
        // What is inside a folder shows as itself.
        const entry = found?.folder ? { type: 'item' as const, id: key.slice(key.indexOf(':') + 1) } : found?.entry;
        return entry && <span key={key} className="it" style={{ width, height, left: index * APART, top: index * APART }}><Face entry={entry} /></span>;
      })}
      {keys.length > 1 && <b>{keys.length}</b>}
    </div>
  );
}

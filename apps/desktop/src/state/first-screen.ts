import { useEffect, useState } from 'react';
import { ask } from '../service';

const read = () => ask({ type: 'firstScreen' }).catch(() => null);

/**
 * The first screen as the iPhone draws it, or `null` when it does not tell, and the way to ask again.
 *
 * It has names and badges of the person, so it is kept only while something shows it.
 */
export function useFirstScreen(): [picture: string | null, again: () => void] {
  const [picture, setPicture] = useState<string | null>(null);
  const [turn, setTurn] = useState(0);
  useEffect(() => {
    let shown = true;
    void read().then((now) => { if (shown) setPicture(now); });
    return () => { shown = false; };
  }, [turn]);
  return [picture, () => { setTurn(turn + 1); }];
}

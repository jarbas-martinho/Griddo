import { useEffect, useState } from 'react';
import { ask, type ServiceError } from '../service';
import { complain } from './messages';

interface FirstScreen {
  picture: string | null;
  /** Whether it may still come, which is not so for an iPhone that does not tell. */
  missed: boolean;
}

/**
 * The first screen as the iPhone draws it, or `null` when there is none, and the way to ask again.
 *
 * It has names and badges of the person, so it is kept only while something shows it.
 */
export function useFirstScreen(): [now: FirstScreen, again: () => void] {
  const [now, setNow] = useState<FirstScreen>({ picture: null, missed: false });
  const [turn, setTurn] = useState(0);
  useEffect(() => {
    let shown = true;
    ask({ type: 'firstScreen' }).then(
      (picture) => { if (shown) setNow({ picture, missed: false }); },
      (problem: unknown) => {
        if (!shown) return;
        setNow({ picture: null, missed: true });
        // The first time, nobody has asked for it.
        if (turn > 0) complain(problem as ServiceError);
      },
    );
    return () => { shown = false; };
  }, [turn]);
  return [now, () => { setTurn(turn + 1); }];
}

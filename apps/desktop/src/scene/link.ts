import type { Link } from '../state/store';
import type { PhoneState } from './phone';

export interface Moment {
  /** How much of the way is ready: nothing, the cable, the lock and the trust. */
  done: 0 | 1 | 2 | 3;
  phone: PhoneState;
}

/** What is still ready after a failure. An iPhone that was seen ready was past the lock and the trust. */
function leftBy({ device, problem: { code } }: Extract<Link, { type: 'failed' }>): Moment['done'] {
  if (code === 'device.refused' || code === 'device.disconnected') return 1;
  return code === 'device.trustDenied' || device.readiness !== 'ready' ? 2 : 3;
}

/** How the scene shows the iPhone, by how far the computer got with it. Without its screens, one that is on is blank. */
export function sceneOf(link: Link): Moment {
  switch (link.type) {
    case 'searching': return { done: 0, phone: 'off' };
    case 'choosing': return { done: 1, phone: 'on' };
    case 'locked': return { done: 1, phone: 'locked' };
    case 'asking': return { done: 2, phone: link.asked ? 'trust' : 'on' };
    case 'failed': return { done: leftBy(link), phone: link.problem.code === 'device.refused' ? 'locked' : 'on' };
    default: return { done: 3, phone: 'on' };
  }
}

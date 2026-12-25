import { useBox } from '../board/box';
import { still } from '../board/flip';
import { AppIcon } from '../parts/app-icon';
import { cx } from '../parts/cx';
import type { ScreensView } from '../service/types';
import { useApp } from '../state/store';
import { BRIDGES, ROUTE, SCENE, SLOTS, TILE_SHAPE, TILES } from './paths';
import { Phone, type PhoneState } from './phone';

const LARGEST = 1.24;
const AIR = 40;
const RIDERS = 9;
const APART_MS = 330;

/** The icons of the apps of this iPhone, in the order of the screens. */
const useIcons = (screens: ScreensView | null): string[] => {
  const items = useApp((state) => state.items);
  if (!screens) return [];
  const { dock, pages } = screens.layout;
  return [...dock, ...pages.flat()].flatMap((entry) => {
    const item = entry.type === 'item' ? items[entry.id] : undefined;
    return item?.kind === 'app' && item.icon ? [item.icon] : [];
  });
};

interface CableSceneProps {
  /** How much of the way is ready: nothing, the cable, the lock and the trust. */
  done: 0 | 1 | 2 | 3;
  phone: PhoneState;
  screens: ScreensView | null;
  /** Whether icons go through the cable. */
  travelling?: boolean;
  arriving?: boolean;
}

/** Square pieces on a table, which turn into line and take the computer to the iPhone. */
export function CableScene({ done, phone, screens, travelling = false, arriving }: CableSceneProps) {
  const [{ width, height }, measure] = useBox();
  const icons = useIcons(screens);
  const all = done >= 3;
  const scale = Math.max(0.01, Math.min(LARGEST, (width - AIR) / SCENE.width, (height - AIR) / SCENE.height));
  const at = (column: number, row: number) => ({ left: SCENE.left + column * SCENE.pitch, top: SCENE.top + row * SCENE.pitch });

  return (
    <div className="scene" ref={measure}>
      <div className="scene-in" style={{ width: SCENE.width, height: SCENE.height, transform: `translate(-50%, -50%) scale(${scale})`, visibility: width ? undefined : 'hidden' }}>
        <span className={cx('feed', done > 0 && 'is-live')} />
        {SLOTS.map(({ column, row, turn, x, y, app }) => {
          const icon = app === null ? undefined : icons[app];
          return (
            <div
              key={`${column},${row}`} className="slot"
              style={{ ...at(column, row), transform: all ? 'none' : `translate(${x}px, ${y}px) rotate(${turn}deg)`, transitionDelay: `${(column + row) * 26}ms` }}
            >
              <svg width={SCENE.tile} height={SCENE.tile} viewBox={`0 0 ${SCENE.tile} ${SCENE.tile}`} aria-hidden="true"><path className="slot-bg" d={TILE_SHAPE} /></svg>
              {icon && <AppIcon id={icon} />}
            </div>
          );
        })}
        {TILES.map(({ column, row, line, turn, step, order }) => {
          const ready = done > step;
          return (
            <div
              key={`${column},${row}`} className={cx('tile', ready && 'is-ok')}
              style={{ ...at(column, row), '--d': `${order * 90}ms`, transform: `rotate(${ready ? 0 : turn}deg)` }}
            >
              <svg viewBox={`0 0 ${SCENE.tile} ${SCENE.tile}`} aria-hidden="true"><path className="tile-bg" d={TILE_SHAPE} /><path className="tile-seg" d={line} /></svg>
            </div>
          );
        })}
        {BRIDGES.map(({ step, before, delay, ...box }, index) => (
          <span key={index} className={cx('bridge', done > step && done > before && 'is-ok')} style={{ ...box, '--d': `${delay}ms` }} />
        ))}
        <span className={cx('plug', all && 'is-in')}><i /></span>
        <div className="phone-at"><Phone state={phone} screens={screens} arriving={arriving} /></div>
        {travelling && !still() && (
          <div className="riders" aria-hidden="true">
            {icons.slice(0, RIDERS).map((icon, index) => (
              <span key={icon} style={{ offsetPath: `path('${ROUTE}')`, animationDelay: `${index * APART_MS}ms` }}><AppIcon id={icon} /></span>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

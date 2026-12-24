import { useBox } from '../board/box';
import { smallFit } from '../board/fit';
import { ScreensRow } from '../board/mini';
import { Button } from '../parts/button';
import { Check } from '../parts/choice';
import { Icon } from '../parts/icon';
import { Note, PathLine, Sheet } from '../parts/panel';
import { platform } from '../parts/platform';
import { openCopiesFolder, type ServiceError } from '../service';
import type { Home } from '../service/types';
import { amountOf, saveCopy } from '../state/copies';
import { complain } from '../state/messages';
import { go } from '../state/navigation';
import { set, useApp, useTexts } from '../state/store';
import { NeedIphone } from './need-iphone';

/** The largest icon of the small screens, the height that they may take, and what is around them on the stage. */
const SMALL = { icon: 34, height: 520, sides: 92, around: 206 };

const openFolder = () => { openCopiesFolder().catch((problem: unknown) => { complain(problem as ServiceError); }); };

/** The screens on paper: what is kept, when it was made and where it is. */
function Paper({ home }: { home: Home }) {
  const { t, stamp } = useTexts();
  const [box, measure] = useBox();
  const folder = useApp(({ copies }) => copies.view?.folder ?? null);
  const { copy, now, grid } = home;
  const fit = smallFit({ width: box.width - SMALL.sides, height: Math.min(SMALL.height, box.height - SMALL.around) }, now.layout.pages.length, grid, SMALL.icon);
  return (
    <main ref={measure} className="stage is-pad"><div className="paper copy-paper">
      <header>
        <span className="tab-ico"><Icon name={copy ? 'lock-simple' : 'archive'} weight="fill" size={18} /></span>
        <div>
          <b>{copy ? t('copy.file', { d: stamp(copy.createdAt) }) : t('w.today')}</b>
          {copy && <span>{t('cp.meta', amountOf(copy))}</span>}
        </div>
      </header>
      {box.width > 0 && <ScreensRow screens={now} fit={fit} className={copy ? undefined : 'is-ghost'} />}
      <footer>
        {copy && folder !== null ? (
          <>
            <Icon name="folder-open" size={17} /><code>{folder}</code>
            <Button kind="ghost" size="sm" onClick={openFolder}>{t('copy.open')}</Button>
          </>
        ) : <span>{t(copy ? 'copy.warn' : 'copy.failS')}</span>}
      </footer>
    </div></main>
  );
}

/** "In Finder: General > Back Up Now" is a place and then a way through its menus. */
function Way({ text, short = false }: { text: string; short?: boolean }) {
  const [place = '', way] = text.split(/: (.*)/s);
  if (way === undefined) return text;
  return <>{!short && `${place}: `}<PathLine text={way} /></>;
}

export function CopyStep() {
  const { t } = useTexts();
  const home = useApp((state) => state.home);
  const complete = useApp((state) => state.fullBackup);
  const saving = useApp(({ copies }) => copies.saving);
  const done = Boolean(home?.copy);
  const next = done
    ? <Button kind="ink" size="lg" icon="clock" onClick={() => { go('usage'); }}>{t('copy.next')}</Button>
    : <Button kind="ink" size="lg" icon="archive" disabled={!home || saving} onClick={() => void saveCopy()}>{t('copy.cta')}</Button>;

  return (
    <>
      {home ? <Paper home={home} /> : <main className="stage is-pad" />}
      <Sheet label={t('nav.copy')} title={t(done ? 'copy.done' : 'copy.title')} lead={t(done ? 'copy.doneSub' : 'copy.sub')} foot={next}>
        {!home && <NeedIphone />}
        <Note icon="warning" tone="warn" title={t('copy.warnT')}>{t('copy.warn')}</Note>
        <dl className="how">
          <dt><Icon name="cloud-check" size={17} />{t('copy.icloudT')}</dt><dd><Way text={t('copy.icloud')} short /></dd>
          <dt><Icon name="desktop" size={17} />{t('copy.pcT')}</dt><dd><Way text={t(`copy.pc.${platform()}`)} /></dd>
        </dl>
        <Check className="big" on={complete} onChange={(on) => { set({ fullBackup: on }); }}>{t('copy.have')}</Check>
      </Sheet>
    </>
  );
}

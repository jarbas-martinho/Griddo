import { Button } from '../parts/button';
import { walk } from '../parts/choice';
import { Icon } from '../parts/icon';
import { Note, Sheet } from '../parts/panel';
import { openContactCopiesFolder, type ServiceError } from '../service';
import { pickContactCopy, planUndo, showContacts } from '../state/contacts';
import { complain } from '../state/messages';
import { useApp, useTexts } from '../state/store';
import { fewOf } from './words';

const SOME = 3;
const openFolder = () => { openContactCopiesFolder().catch((problem: unknown) => { complain(problem as ServiceError); }); };

/** The contacts as they were before each change. */
export function ContactCopies() {
  const texts = useTexts();
  const { t, stamp } = texts;
  const { copies: view, copy: picked, planning } = useApp(({ contacts }) => contacts);
  const list = view?.copies ?? [];
  const chosen = list.find(({ copy }) => copy.id === picked) ?? list[0];
  const back = <Button kind="ghost" size="lg" onClick={() => { showContacts('review'); }}>{t('ct.done.back')}</Button>;
  if (!view || !chosen) {
    return (
      <>
        <main className="stage is-pad"><div className="paper empty-paper"><div className="empty"><Icon name="archive" weight="regular" size={40} /><h2>{t('ct.cp.none')}</h2><p>{t('ct.cp.noneS')}</p></div></div></main>
        <Sheet label={t('nav.contacts')} title={t('ct.cp.title')} foot={back} />
      </>
    );
  }
  const { copy, different, isDamaged } = chosen;
  return (
    <>
      <main className="stage is-scroll">
        <div className="copies" role="radiogroup" aria-label={t('ct.cp.title')} onKeyDown={(event) => { walk(event, list.map((one) => one.copy.id), copy.id, pickContactCopy); }}>
          {list.map((one) => (
            <button
              key={one.copy.id} type="button" className="copy-card" role="radio" aria-checked={one === chosen} tabIndex={one === chosen ? 0 : -1}
              onClick={() => { pickContactCopy(one.copy.id); }}
            >
              <span className="cc-head"><Icon name="archive" size={17} /><b>{stamp(one.copy.createdAt)}</b><i>{t('ct.cp.size', { n: one.copy.cards })}</i></span>
              <span className="cc-names">{one.isDamaged ? t('ct.cp.damaged') : fewOf(one.names, SOME, texts)}</span>
            </button>
          ))}
        </div>
      </main>
      <Sheet
        label={t('nav.contacts')} title={stamp(copy.createdAt)} lead={t('ct.cp.s', { n: copy.cards })}
        foot={(
          <>
            <Button kind="ink" size="lg" icon="arrow-counter-clockwise" disabled={isDamaged || !different || planning} onClick={() => void planUndo(copy, 'copies')}>{t(different ? 'ct.cp.cta' : 'ct.cp.ctaNone', { n: different })}</Button>
            {back}
          </>
        )}
      >
        {isDamaged ? <Note icon="warning" tone="danger">{t('fail.contactCopy.damaged')}</Note>
          : different ? <Note icon="info">{t('ct.cp.only')}</Note> : <Note icon="check" tone="ok">{t('ct.cp.same')}</Note>}
        <dl className="facts"><div><dt>{t('copy.where')}</dt><dd><code>{view.folder}</code></dd></div><div><dt>{t('ct.cp.format')}</dt><dd>vCard (.vcf)</dd></div></dl>
        <div className="row"><Button size="sm" icon="folder-open" onClick={openFolder}>{t('copy.open')}</Button></div>
        <p className="small">{t('ct.cp.note')}</p>
      </Sheet>
    </>
  );
}

import { fewOf } from '../contacts/words';
import { Button } from '../parts/button';
import { Dialog } from '../parts/dialog';
import { Note } from '../parts/panel';
import { changesOf, losesSomething } from '../state/contact-fields';
import { writeContacts } from '../state/contacts';
import { set, useApp, useTexts } from '../state/store';

const close = () => { set({ dialog: null }); };
const SOME = 5;

/** The last question before the account changes. The list is exactly what would be written. */
export function ContactsWriteDialog() {
  const texts = useTexts();
  const { t, stamp } = texts;
  const asked = useApp(({ contacts }) => contacts.asked);
  if (!asked) return null;
  const { contacts, gone } = asked.plan;
  const n = contacts.length;
  const isUndo = asked.type === 'undo';
  const losing = contacts.filter(({ before, after }) => losesSomething(changesOf(before, after))).map(({ name }) => name);
  return (
    <Dialog
      title={t(isUndo ? 'ct.w.undoT' : 'ct.w.t', { n })} onClose={close}
      foot={<><Button onClick={close}>{t('g.cancel')}</Button><Button kind="ink" data-autofocus onClick={() => void writeContacts()}>{t(isUndo ? 'ct.w.undoGo' : 'ct.w.go', { n })}</Button></>}
    >
      <p className="lead">{isUndo && asked.copiedAt ? t('ct.w.undoS', { a: stamp(asked.copiedAt) }) : t('ct.w.s')}</p>
      {losing.length > 0 && <Note icon="warning" tone="warn">{t('ct.w.loses', { n: losing.length, a: fewOf(losing, SOME, texts) })}</Note>}
      {gone > 0 && <Note icon="info">{t('ct.w.gone', { n: gone })}</Note>}
      <div className="dlg-apps" role="list" aria-label={t('ct.w.who')} tabIndex={0}>{contacts.map(({ id, name }) => <span key={id} role="listitem">{name}</span>)}</div>
      <div className="sent">
        <b id="ct-does">{t('ct.w.does')}</b>
        <ul aria-labelledby="ct-does"><li>{t('ct.w.does1')}</li><li>{t('ct.w.does2')}</li><li>{t('ct.w.does3')}</li></ul>
        <b id="ct-not">{t('ct.w.not')}</b>
        <ul aria-labelledby="ct-not" className="no"><li>{t('ct.w.not1')}</li><li>{t('ct.w.not2')}</li></ul>
      </div>
    </Dialog>
  );
}

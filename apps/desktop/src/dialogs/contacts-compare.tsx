import { Face } from '../contacts/face';
import { labelText } from '../contacts/words';
import { Button } from '../parts/button';
import { cx } from '../parts/cx';
import { Dialog } from '../parts/dialog';
import { Note } from '../parts/panel';
import { set, useApp, useTexts } from '../state/store';

const close = () => { set({ dialog: null }); };

/** Contacts that may be the same person, side by side. Griddo only shows them. */
export function ContactsCompareDialog() {
  const texts = useTexts();
  const { t } = texts;
  const { compared, open } = useApp(({ contacts }) => contacts);
  if (!compared || !open) return null;
  const contacts = compared.contacts.flatMap((id) => open.contacts.find((one) => one.id === id) ?? []);
  const isSame = (what: (typeof compared.common)[number]) => compared.common.includes(what);
  return (
    <Dialog title={t('ct.g.repeated')} className="is-wide" onClose={close} foot={<Button kind="ink" data-autofocus onClick={close}>{t('g.close')}</Button>}>
      <p className="lead">{t('ct.cmp.s', { a: compared.common.map((what) => t(`ct.same.${what}`)).join(', ') })}</p>
      <div className="two">
        {contacts.map(({ id, name, now, lists }) => (
          <div key={id} className="vcard">
            <Face name={name} /><h3>{name}</h3>
            <dl>
              {now.company && <div><dt>{t('ct.f.company')}</dt><dd>{now.company}</dd></div>}
              {now.phones.map(({ label, value }, place) => <div key={place} className={cx(isSame('phone') && 'same')}><dt>{labelText(label, texts)}</dt><dd>{value}</dd></div>)}
              {now.emails.map(({ label, value }, place) => <div key={place} className={cx(isSame('email') && 'same')}><dt>{t('ct.l.emails')}, {labelText(label, texts)}</dt><dd>{value}</dd></div>)}
              {lists.length > 0 && <div><dt>{t('ct.inLists')}</dt><dd>{lists.join(', ')}</dd></div>}
            </dl>
          </div>
        ))}
      </div>
      <Note icon="device-mobile">{t('ct.cmp.how')}</Note>
    </Dialog>
  );
}

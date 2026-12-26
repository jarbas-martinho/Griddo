import { Button } from '../parts/button';
import { Dialog } from '../parts/dialog';
import { editedIn, leave } from '../state/contacts';
import { set, useApp, useTexts } from '../state/store';

const close = () => { set({ dialog: null }); };

/** What the person wrote in the contacts and did not send goes away with the account. */
export function ContactsLeaveDialog() {
  const { t } = useTexts();
  const n = useApp(({ contacts }) => editedIn(contacts));
  return (
    <Dialog title={t('ct.lv.t')} onClose={close} foot={<><Button data-autofocus onClick={close}>{t('g.cancel')}</Button><Button kind="danger" onClick={() => void leave()}>{t('ct.lv.go')}</Button></>}>
      <p className="lead">{t('ct.lv.s', { n })}</p>
    </Dialog>
  );
}

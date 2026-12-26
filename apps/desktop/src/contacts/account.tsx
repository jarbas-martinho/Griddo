import { askToLeave, openContactCopies, readAgain } from '../state/contacts';
import { useApp, useTexts } from '../state/store';

/** The open account, and what there is to do with it. */
export function Account() {
  const { t } = useTexts();
  const open = useApp(({ contacts }) => contacts.open);
  if (!open) return null;
  return (
    <div className="account">
      <b>{open.account}</b>
      <button type="button" className="link" onClick={() => void readAgain()}>{t('ct.again')}</button>
      <button type="button" className="link" onClick={() => void openContactCopies()}>{t('ct.copies', { a: open.copies })}</button>
      <button type="button" className="link" onClick={askToLeave}>{t('ct.leave')}</button>
    </div>
  );
}

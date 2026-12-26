import { Button } from '../parts/button';
import { Dialog } from '../parts/dialog';
import { Details } from '../parts/panel';
import { asUrl } from '../state/ai';
import { askAi } from '../state/contacts';
import { set, useApp, useTexts } from '../state/store';

/** A line of the table that is sent, as a person writes it. The table itself is in the whole request. */
function plain(line: string): string {
  const [name = '', surname = '', job = ''] = line.split('|').map((part) => part.trim());
  return [`${name} ${surname}`.trim(), job].filter(Boolean).join(', ');
}

const close = () => { set({ dialog: null }); };

/** Everything that the AI would get about the contacts. Nothing was sent to show it. */
export function ContactsAiDialog() {
  const { t } = useTexts();
  const question = useApp(({ contacts }) => contacts.question);
  if (!question) return null;
  const { address, model, names, text, instructions } = question;
  const p = question.provider ?? asUrl(address)?.host ?? address;
  const n = names.length;
  return (
    <Dialog
      title={t('ct.ai.t')} onClose={close}
      foot={<><Button onClick={close}>{t('g.cancel')}</Button><Button kind="ink" data-autofocus onClick={() => void askAi()}>{t('ct.ai.send', { n })}</Button></>}
    >
      <p className="lead">{t('ct.ai.s')}</p>
      <div className="sent">
        <b id="ct-sent">{t('ct.ai.sent', { p })}</b>
        <ul aria-labelledby="ct-sent"><li>{t('ct.ai.sent1', { n })}</li></ul>
        <b id="ct-kept">{t('ct.ai.kept')}</b>
        <ul aria-labelledby="ct-kept" className="no"><li>{t('ct.ai.kept1')}</li><li>{t('ct.ai.kept2')}</li></ul>
      </div>
      <div className="dlg-apps" role="list" aria-label={t('ct.ai.list')} tabIndex={0}>{names.map((name, place) => <span key={place} role="listitem">{plain(name)}</span>)}</div>
      <Details title={t('ct.ai.whole')}>
        <dl className="facts">
          <div><dt>{t('key.address')}</dt><dd>{address}</dd></div>
          {model && <div><dt>{t('key.model')}</dt><dd>{model}</dd></div>}
        </dl>
        <pre className="sent-text" role="region" aria-label={t('sent.rules')} tabIndex={0}>{instructions}</pre>
        <pre className="sent-text" role="region" aria-label={t('sent.yours')} tabIndex={0}>{text}</pre>
      </Details>
      <p className="small">{t('ct.ai.note')} {t('sent.keeps')}</p>
    </Dialog>
  );
}

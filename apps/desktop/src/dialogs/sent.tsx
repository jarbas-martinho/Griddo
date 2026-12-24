import { Button } from '../parts/button';
import { Dialog } from '../parts/dialog';
import { Details } from '../parts/panel';
import { asUrl } from '../state/ai';
import { set, useApp, useTexts } from '../state/store';

const close = () => { set({ dialog: null }); };

/** Every word that the AI would get. Nothing was sent to show it. */
export function SentDialog() {
  const { t } = useTexts();
  const sent = useApp(({ suggestion }) => suggestion.sent);
  if (!sent) return null;
  const { address, model, text, instructions } = sent;
  const p = sent.provider ?? asUrl(address)?.host ?? address;
  return (
    <Dialog title={t('sent.title', { p })} className="sent-dialog" onClose={close} foot={<Button kind="ink" data-autofocus onClick={close}>{t('g.close')}</Button>}>
      <p className="lead">{t('sent.lead')}</p>
      <dl className="facts">
        <div><dt>{t('key.address')}</dt><dd>{address}</dd></div>
        {model && <div><dt>{t('key.model')}</dt><dd>{model}</dd></div>}
      </dl>
      <pre className="sent-text" role="region" aria-label={t('sent.yours')} tabIndex={0}>{text}</pre>
      <Details title={t('sent.rules')}><pre className="sent-text" role="region" aria-label={t('sent.rules')} tabIndex={0}>{instructions}</pre></Details>
      <p className="small">{t('sent.keeps')}</p>
    </Dialog>
  );
}

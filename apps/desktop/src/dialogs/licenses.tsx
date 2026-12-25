import { useEffect, useState } from 'react';
import { Button } from '../parts/button';
import { Dialog } from '../parts/dialog';
import { Note } from '../parts/panel';
import { set, useTexts } from '../state/store';

const close = () => { set({ dialog: null }); };

/** Written by `scripts/notices.mjs` next to the page, only when the program is built. */
const FILE = 'notices.txt';
const OPENING = 'Griddo is made with the work of many people. Each part keeps its own license.';

/** The licenses, or nothing. Who serves the page may answer a name that it does not know with the page itself. */
async function read(): Promise<string> {
  try {
    const text = await (await fetch(FILE)).text();
    return text.startsWith(OPENING) ? text.slice(OPENING.length).trim() : '';
  } catch {
    return '';
  }
}

/** The licenses of the work of others that is inside Griddo, as each one asks. */
export function LicensesDialog() {
  const { t } = useTexts();
  const [text, setText] = useState<string>();
  useEffect(() => {
    let here = true;
    void read().then((found) => { if (here) setText(found); });
    return () => { here = false; };
  }, []);
  return (
    <Dialog title={t('lic.title')} className="sent-dialog" onClose={close} foot={<Button kind="ink" data-autofocus onClick={close}>{t('g.close')}</Button>}>
      <p className="lead">{t('lic.lead')}</p>
      {text && <pre className="sent-text" role="region" aria-label={t('lic.title')} tabIndex={0}>{text}</pre>}
      {text === '' && <Note icon="info">{t('lic.none')}</Note>}
    </Dialog>
  );
}

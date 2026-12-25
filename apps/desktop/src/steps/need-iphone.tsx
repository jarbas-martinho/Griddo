import { Button } from '../parts/button';
import { Note } from '../parts/panel';
import { go } from '../state/navigation';
import { asksFor } from '../state/phone';
import { useApp, useTexts } from '../state/store';

/** For the steps that are about an iPhone, while there is none that is open. It may be on the cable already, waiting for something. */
export function NeedIphone() {
  const texts = useTexts();
  const { t } = texts;
  const link = useApp((state) => state.link);
  return (
    <Note icon="plugs" tone="warn" title={asksFor(link, texts) ?? t(link.type === 'opening' ? 'connect.reading' : 'copy.emptyT')}>
      <Button kind="ghost" size="sm" onClick={() => { go('connect'); }}>{t('nav.connect')}</Button>
    </Note>
  );
}

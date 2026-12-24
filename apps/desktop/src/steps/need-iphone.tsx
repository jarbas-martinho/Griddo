import { Button } from '../parts/button';
import { Note } from '../parts/panel';
import { go } from '../state/navigation';
import { useTexts } from '../state/store';

/** For the steps that are about an iPhone, while there is none. */
export function NeedIphone() {
  const { t } = useTexts();
  return (
    <Note icon="plugs" tone="warn" title={t('copy.emptyT')}>
      <Button kind="ghost" size="sm" onClick={() => { go('connect'); }}>{t('nav.connect')}</Button>
    </Note>
  );
}

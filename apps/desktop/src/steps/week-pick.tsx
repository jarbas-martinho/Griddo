import { Select } from '../parts/choice';
import { setIdleWeeks } from '../state/clean';
import { useApp, useTexts } from '../state/store';

const DAYS = 7;
const WEEKS = [2, 3, 4, 8, 12, 26];

/** For how long an app may be idle before it is suggested. */
export function WeekPick({ label, disabled }: { label: string; disabled?: boolean }) {
  const { t } = useTexts();
  const days = useApp(({ settings }) => settings.cleanup.unusedDays);
  // Somebody may have written another number in the file with the settings.
  const options = [...new Set([...WEEKS.map((weeks) => weeks * DAYS), days])].sort((one, other) => one - other);
  return (
    <Select
      label={label} value={days} disabled={disabled} onPick={(picked) => void setIdleWeeks(picked / DAYS)}
      options={options.map((n) => [n, n % DAYS ? t('clean.days', { n }) : t('clean.weeks', { w: n / DAYS })] as const)}
    />
  );
}

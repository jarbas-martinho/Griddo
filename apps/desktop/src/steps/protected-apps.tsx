import { useApp } from '../state/store';
import { protect } from '../state/usage';
import { AppPick } from './app-pick';

/** The apps of this iPhone that the person protected, besides the kinds that Griddo always protects. */
export function ProtectedApps({ label }: { label: string }) {
  const apps = useApp((state) => state.apps) ?? [];
  const mine = useApp(({ settings }) => settings.protections.bundleIds);
  const known = apps.map(({ bundleId, name, protection }) => ({ id: bundleId, name, icon: bundleId, free: protection === null }));
  return (
    <AppPick
      label={label} picked={known.filter(({ id }) => mine.includes(id))} others={known.filter(({ id, free }) => free && !mine.includes(id))}
      onToggle={(id) => void protect(id, !mine.includes(id))}
    />
  );
}

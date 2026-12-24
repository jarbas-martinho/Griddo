import { ask } from '../service';
import { get, set } from './store';

/** Reads the installed apps again, with what is known about each one. */
export async function reviewApps(): Promise<void> {
  const device = get().home?.device.id;
  const apps = await ask({ type: 'cleanup' });
  if (get().home?.device.id === device) set({ apps });
}

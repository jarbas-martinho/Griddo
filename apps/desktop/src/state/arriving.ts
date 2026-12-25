import { ask } from '../service';
import type { PhonePicture } from '../service/types';
import { contentOf } from './files';
import { say } from './messages';
import { get, patch, type State, texts } from './store';
import { addPictures } from './usage';

/** After a failure, which rarely is over in a moment, it waits this many times longer. */
const PATIENCE = 5;

/** Whether the next screenshot has a place on the table. The demonstration has nobody to take it. */
const wanted = ({ home, link, settings: { pictures }, usage }: State): boolean =>
  pictures.fromIphone && link.type === 'open' && home !== null && home.device.connection !== 'simulated'
  && (usage.state === 'start' || usage.state === 'pictures') && usage.pictures.length < pictures.most;

const fileOf = ({ name, source }: PhonePicture): File => {
  const bytes = Uint8Array.from(atob(contentOf(source)), (letter) => letter.charCodeAt(0));
  return new File([bytes], name.slice(name.lastIndexOf('/') + 1), { type: 'image/png' });
};

/** Puts the screenshots that the person takes from now on beside the other pictures, until the returned function is called. */
export function watchPictures(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let stopped = false;
  let started = false;

  /** Looks once, and says how many times the usual wait comes after it. */
  const look = async (): Promise<number> => {
    if (!wanted(get())) return 1;
    const id = get().home?.device.id;
    try {
      const picture = await ask({ type: 'newPicture', have: started ? get().usage.taken : null });
      started = true;
      // The person may have gone on, or changed the iPhone, while the answer was on its way.
      if (stopped || !wanted(get()) || get().home?.device.id !== id) return 1;
      patch('usage', { watching: true });
      if (!picture) return 1;
      if (await addPictures([fileOf(picture)])) patch('usage', ({ taken }) => ({ taken: [...taken, picture.name] }));
      const { pictures } = get().usage;
      say(texts().t('usage.ready', { n: pictures.length }));
      // There may be another one already.
      return 0;
    } catch {
      // Choosing the files still works, which is what the page goes back to saying.
      if (!stopped) patch('usage', { watching: false });
      return PATIENCE;
    }
  };

  const turn = async () => {
    const waits = await look();
    if (!stopped) timer = setTimeout(() => void turn(), waits * get().settings.pictures.lookSeconds * 1000);
  };
  void turn();
  return () => {
    stopped = true;
    clearTimeout(timer);
    patch('usage', { watching: false });
  };
}

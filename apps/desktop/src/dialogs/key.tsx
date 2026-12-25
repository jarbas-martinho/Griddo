import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { Button } from '../parts/button';
import { Check, Select, walk } from '../parts/choice';
import { Dialog } from '../parts/dialog';
import { Note } from '../parts/panel';
import { platform } from '../parts/platform';
import { openKeyPage, type ServiceError } from '../service';
import type { Provider } from '../service/types';
import { aiPlace } from '../state/ai';
import { complain, say, toast } from '../state/messages';
import { changeAi, forgetKey, isPassing, listModels, saveKey } from '../state/settings';
import { get, set, useApp, useTexts } from '../state/store';
import { chooseWho } from '../state/suggest';

function Providers({ disabled, onPick }: { disabled: boolean; onPick: (id: string) => void }) {
  const { t } = useTexts();
  const { providers, provider } = useApp(({ ai }) => ai);
  const ids = providers.map(({ id }) => id);
  const about = ({ company, address }: Provider) => company ?? t(address ? 'key.here' : 'key.otherS');
  return (
    <div className="provs" role="radiogroup" aria-label={t('key.provider')} onKeyDown={(event) => { walk(event, ids, provider, onPick); }}>
      {providers.map((one) => (
        <button
          key={one.id} type="button" role="radio" aria-checked={one.id === provider} tabIndex={one.id === provider ? 0 : -1}
          disabled={disabled} onClick={() => { onPick(one.id); }}
        >
          <b>{one.name ?? t('key.other')}</b><i>{about(one)}</i>
        </button>
      ))}
    </div>
  );
}

/** The models that the provider listed. Before the test, only the one in use. */
function Models({ onPick }: { onPick: (model: string) => void }) {
  const { t } = useTexts();
  const listed = useApp(({ models }) => models);
  const model = useApp(({ ai }) => ai.model);
  const options = (listed ?? []).map(({ id, name }) => [id, name] as const);
  if (model && !options.some(([id]) => id === model)) options.unshift([model, model]);
  return (
    <div className="lbl">
      <span>{t('key.model')}</span>
      <Select
        className="is-field" label={t('key.model')} value={model ?? ''} disabled={!listed?.length} onPick={onPick}
        options={model ? options : [['', t(listed ? 'key.none' : 'key.after')], ...options]}
      />
      {!listed && model && <p className="small">{t('key.after')}</p>}
    </div>
  );
}

/** Where a person chooses their own AI. The key goes to the password manager of the system and is never shown again. */
export function KeyDialog() {
  const texts = useTexts();
  const { t } = texts;
  const { providers, provider, hasKey, canKeepKey, ready } = useApp(({ ai }) => ai);
  const addresses = useApp(({ settings }) => settings.ai.addresses);
  const passing = useApp((state) => isPassing(state, provider));
  const chosen = providers.find(({ id }) => id === provider);
  const [key, setKey] = useState('');
  const [address, setAddress] = useState<string>();
  const [keep, setKeep] = useState(!passing);
  const [state, setState] = useState<'idle' | 'testing' | 'works'>('idle');
  const [problem, setProblem] = useState<string | null>(null);
  /** The last choices that passed the test, which giving up goes back to, and whether the AI is ready with them. */
  const good = useRef({ choices: get().settings.ai, ready: get().ai.ready });
  /** An answer may come after the person gave up. */
  const here = useRef(true);
  useEffect(() => {
    here.current = true;
    return () => { here.current = false; };
  }, []);

  /** A provider without an address is the one that the person describes. */
  const open = chosen?.address === '';
  const place = address ?? addresses[provider] ?? '';
  const wantsKey = open || chosen?.needsKey === true;
  const typed = wantsKey && key.trim() !== '';
  /** A key belongs to its address, so nothing is known about the one of an address that was not kept yet. */
  const moved = open && place.trim() !== (addresses[provider] ?? '');
  const saved = hasKey && !moved;
  const missing = (chosen?.needsKey === true && !hasKey && !typed) || (open && !place.trim());
  const testing = state === 'testing';

  /** The internet has nothing to do with an AI that runs on this computer. */
  const why = (found: ServiceError) => {
    const { ai, settings } = get();
    const { name, here: isHere } = aiPlace(ai, settings.ai);
    return found.code === 'ai.unreachable' && isHere ? t('key.hereOff', { a: name }) : texts.failure(found);
  };

  const close = () => { set({ dialog: null }); };
  const giveUp = async () => {
    close();
    if (get().settings.ai !== good.current.choices) await changeAi(good.current.choices);
    // Without a key the AI cannot be the one chosen.
    if (!get().ai.ready && get().suggestion.by === 'ai') chooseWho('rules');
  };
  const takeIt = () => {
    const { ai, settings } = get();
    // One that still needs a model is better than none, but not than the one that works.
    if (!ai.ready && good.current.ready) return;
    good.current = { choices: settings.ai, ready: ai.ready };
    if (ai.ready) chooseWho('ai');
  };

  const startAgain = () => { setState('idle'); setProblem(null); };
  const pickProvider = (id: string) => {
    if (id === provider || testing) return;
    startAgain();
    setKey('');
    setKeep(!isPassing(get(), id));
    setAddress(undefined);
    void changeAi({ provider: id });
  };
  const test = async () => {
    if (missing || testing) return;
    setState('testing');
    setProblem(null);
    if (moved) {
      const kept = await changeAi({ addresses: { ...addresses, [provider]: place.trim() } });
      if (!here.current) return;
      // Without the new address, the key would go to the one from before.
      if (!kept) { setState('idle'); return; }
      setAddress(undefined);
    }
    const found = typed ? await saveKey(key, keep && canKeepKey, () => here.current) : await listModels();
    if (!here.current) return;
    setState(found ? 'idle' : 'works');
    const text = found && why(found);
    setProblem(text);
    if (text) { say(text); return; }
    setKey('');
    const { ai } = get();
    say(t(ai.ready ? (wantsKey && ai.hasKey ? 'key.ok' : 'key.works') : 'key.pick'));
    takeIt();
  };
  const pickModel = async (model: string) => {
    await changeAi({ models: { ...get().settings.ai.models, [provider]: model } });
    if (here.current && state === 'works') takeIt();
  };
  const remove = async () => {
    await forgetKey();
    const isGone = !get().ai.hasKey;
    await giveUp();
    if (isGone) toast(t('key.removed'));
  };
  const onEnter = (event: KeyboardEvent) => { if (event.key === 'Enter') void test(); };

  return (
    <Dialog
      title={t('key.title')} className="key-dialog" onClose={() => void giveUp()}
      foot={(
        <>
          {saved && <Button kind="ghost" disabled={testing} onClick={() => void remove()}>{t('key.remove')}</Button>}
          <span className="grow" />
          {state === 'works'
            ? <Button kind="ink" icon="check" disabled={!ready} onClick={close}>{t('key.done')}</Button>
            : (
              <>
                <Button onClick={() => void giveUp()}>{t('g.cancel')}</Button>
                <Button kind="ink" disabled={missing || testing} onClick={() => void test()}>{t(testing ? 'key.testing' : 'key.save')}</Button>
              </>
            )}
        </>
      )}
    >
      <p className="lead">{t('key.sub')}</p>
      <Providers disabled={testing} onPick={pickProvider} />
      {!wantsKey && <Note icon="cpu" tone="ok">{t('key.local')}</Note>}
      {open && (
        <label className="lbl">
          <span>{t('key.address')}</span>
          <input
            className="field mono" type="url" spellCheck={false} autoComplete="off" placeholder="http://localhost:8080/v1"
            value={place} readOnly={testing} onKeyDown={onEnter} onChange={({ target }) => { startAgain(); setAddress(target.value); }}
          />
        </label>
      )}
      {wantsKey && (
        <div className="lbl">
          <span className="lbl-row">
            <label htmlFor="ai-key">{t(open ? 'key.optional' : 'key.key')}</label>
            {chosen.keyPage && <button type="button" className="link" onClick={() => void openKeyPage(chosen).catch(complain)}>{t('key.get')}</button>}
          </span>
          <input
            id="ai-key" data-autofocus className="field mono" type="password" spellCheck={false} autoComplete="off" value={key}
            placeholder={saved ? t(passing ? 'key.passing' : 'key.saved') : undefined} readOnly={testing} onKeyDown={onEnter} onChange={({ target }) => { startAgain(); setKey(target.value); }}
          />
          {canKeepKey
            ? (
              // With nothing written there is nothing to keep, and it only tells where the key that is there went.
              <Check on={keep} onChange={setKeep} disabled={testing || (saved && !typed)}>
                {t('key.keep')}<span className="small">{t(`key.vault.${platform()}`)}</span>
              </Check>
            )
            : <p className="small">{t('key.noVault')}</p>}
        </div>
      )}
      <Models onPick={(model) => void pickModel(model)} />
      {problem && <Note icon="warning" tone="danger" isAnswer>{problem}</Note>}
      {state === 'works' && <Note icon="check" tone="ok" isAnswer>{t(!ready ? 'key.pick' : wantsKey && hasKey ? 'key.ok' : 'key.works')}</Note>}
    </Dialog>
  );
}

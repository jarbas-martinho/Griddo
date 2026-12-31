import { useState } from 'react';
import { useShallow } from 'zustand/react/shallow';
import { Board } from '../board/board';
import { Face, isWidget } from '../board/face';
import { scrollToScreen } from '../board/scroll';
import { Button } from '../parts/button';
import { walk } from '../parts/choice';
import { Icon } from '../parts/icon';
import { Note, Sheet } from '../parts/panel';
import type { Entry, OrganizeOptions } from '../service/types';
import { aiPlace } from '../state/ai';
import { countApps } from '../state/draft';
import { allItems, keyOf } from '../state/layout';
import { go } from '../state/navigation';
import { saveSettings } from '../state/settings';
import { patch, set, useApp, useTexts } from '../state/store';
import { chooseWho, dropSuggestion, keepSuggestion, showWhatIsSent, stopThinking, suggest } from '../state/suggest';
import { NeedIphone } from './need-iphone';
import { MakerSheet, MakerStage, WidgetsSection } from './widgets';

type Style = OrganizeOptions['style'];

/** The screens that each way makes, row by row: `w` is a widget, `a` a daily app, `b` work and `f` a folder. */
const WAYS: Record<Style, string[]> = {
  routine: ['wwww/aaaa/aaaa/aaaa', 'wwww/wwww/bbbb/bbbb', 'ffff/ff'],
  subject: ['wwaa/wwaa/aaaa/aaaa', 'ffff/ffff/ffff'],
  minimal: ['wwww/wwww/aaaa/ffff'],
};
const STYLES: Style[] = ['routine', 'subject', 'minimal'];

function StyleArt({ style }: { style: Style }) {
  const screens = WAYS[style];
  return (
    <svg viewBox="0 0 72 34" aria-hidden="true">
      {screens.map((rows, place) => (
        <g key={place} transform={`translate(${(72 - screens.length * 24) / 2 + place * 24} 1)`}>
          <rect width="21" height="32" rx="4.5" className="sa-page" />
          {rows.split('/').flatMap((row, y) => Array.from(row, (kind, x) => (
            <rect key={`${x} ${y}`} x={2.6 + x * 4.1} y={3.2 + y * 6.6} width="3.4" height="3.4" rx="1" className={`sa-${kind}`} />
          )))}
        </g>
      ))}
    </svg>
  );
}

function Styles() {
  const { t } = useTexts();
  const organize = useApp(({ settings }) => settings.organize);
  const pick = (style: Style) => { void saveSettings({ organize: { ...organize, style } }); };
  return (
    <div className="styles" role="radiogroup" aria-label={t('ai.styleL')} onKeyDown={(event) => { walk(event, STYLES, organize.style, pick); }}>
      {STYLES.map((style) => (
        <button
          key={style} type="button" role="radio" aria-checked={style === organize.style} tabIndex={style === organize.style ? 0 : -1}
          onClick={() => { pick(style); }}
        >
          <StyleArt style={style} /><span><b>{t(`ai.s.${style}`)}</b><i>{t(`ai.s.${style}S`)}</i></span>
        </button>
      ))}
    </div>
  );
}

/** Rules of this computer, or the AI of the person. */
function Who() {
  const { t } = useTexts();
  const by = useApp(({ suggestion }) => suggestion.by);
  const ai = useApp((state) => state.ai);
  const choices = useApp(({ settings }) => settings.ai);
  const { name, here } = aiPlace(ai, choices);
  return (
    <fieldset className="who">
      <legend>{t('ai.who')}</legend>
      <label>
        <input type="radio" name="who" checked={by === 'rules'} onChange={() => { chooseWho('rules'); }} />
        <span className="rd" /><span><b>{t('ai.byRules')}</b><i>{t('ai.byRulesS')}</i></span>
      </label>
      <label>
        <input type="radio" name="who" checked={by === 'ai'} onChange={() => { chooseWho('ai'); }} />
        <span className="rd" />
        <span><b>{ai.ready ? t(here ? 'ai.byLocal' : 'ai.byAi', { p: name }) : t('ai.noKey')}</b><i>{t('ai.byAiS')}</i></span>
        <button type="button" className="link" onClick={(event) => { event.preventDefault(); set({ dialog: 'key' }); }}>{t(ai.ready ? 'g.change' : 'ai.addKey')}</button>
      </label>
    </fieldset>
  );
}

function Problem() {
  const texts = useTexts();
  const { t } = texts;
  const { by, problem } = useApp(({ suggestion }) => suggestion);
  const name = useApp(({ ai, settings }) => aiPlace(ai, settings.ai).name);
  if (!problem) return null;
  const refused = problem.code === 'ai.wrongKey';
  const useRules = () => {
    chooseWho('rules');
    void suggest();
  };
  return (
    <Note icon="warning" tone="danger" title={refused ? t('ai.badT', { p: name }) : t('ai.failT')} isAnswer>
      {refused ? t('ai.badS') : texts.failure(problem)}
      {by === 'ai' && (
        <div className="row">
          <Button size="sm" onClick={useRules}>{t('ai.badRules')}</Button>
          {refused && <Button kind="ghost" size="sm" onClick={() => { set({ dialog: 'key' }); }}>{t('ai.badKey')}</Button>}
        </div>
      )}
    </Note>
  );
}

function WhatIsSent() {
  const { t } = useTexts();
  const [shown, setShown] = useState(false);
  const by = useApp(({ suggestion }) => suggestion.by);
  const ready = useApp(({ ai, home }) => ai.ready && home !== null);
  return (
    <>
      <button type="button" className="link what" aria-expanded={shown} onClick={() => { setShown(!shown); }}>{t('ai.what')}</button>
      {shown && (by === 'rules' ? <Note icon="shield-check" tone="ok">{t('ai.sentRules')}</Note> : (
        <div className="sent">
          <b>{t('ai.sentY')}</b>
          <ul><li>{t('ai.sentY1')}</li><li>{t('ai.sentY2')}</li><li>{t('ai.sentY3')}</li></ul>
          <b>{t('ai.sentN')}</b>
          <ul className="no"><li>{t('ai.sentN1')}</li><li>{t('ai.sentN2')}</li></ul>
          {ready && <button type="button" className="link" onClick={() => void showWhatIsSent()}>{t('ai.sentAll')}</button>}
        </div>
      ))}
    </>
  );
}

function Ask() {
  const { t } = useTexts();
  const missing = useApp(({ home }) => home === null);
  const { by, words } = useApp(({ suggestion }) => suggestion);
  return (
    <Sheet
      label={t('nav.screens')} title={t('scr.title')} lead={t('scr.sub')}
      foot={<Button kind="ink" size="lg" icon="arrow-right" disabled={missing} onClick={() => { go('write'); }}>{t('scr.next')}</Button>}
    >
      {missing && <NeedIphone />}
      <section className="ask">
        <h2>{t('ai.title')}</h2>
        <Styles />
        <Who />
        {by === 'ai' && (
          <label className="lbl">
            <span>{t('ai.note')}</span>
            <textarea className="field" rows={2} placeholder={t('ai.notePh')} value={words} onChange={({ target }) => { patch('suggestion', { words: target.value }); }} />
          </label>
        )}
        <Problem />
        <Button className="wide" icon="squares-four" disabled={missing} onClick={() => void suggest()}>{t('ai.go')}</Button>
        <WhatIsSent />
      </section>
      <WidgetsSection />
    </Sheet>
  );
}

function Thinking() {
  const { t } = useTexts();
  const layout = useApp(({ home }) => home?.draft.layout);
  const items = useApp((state) => state.items);
  const name = useApp(({ ai, settings }) => aiPlace(ai, settings.ai).name);
  if (!layout) return null;
  const w = allItems(layout).filter((id) => isWidget(items[id])).length;
  const steps = [t('ai.th1', { n: countApps(layout, items), w }), t('ai.th2', { p: name }), t('ai.th3')];
  return (
    <Sheet
      label={t('nav.screens')} title={t('ai.thT')} lead={t('ai.thS')}
      foot={<Button size="lg" icon="stop-circle" onClick={stopThinking}>{t('ai.stop')}</Button>}
    >
      <ol className="checks">
        {steps.map((step, place) => (
          <li key={step} className={place === 0 ? 'is-ok' : place === 1 ? 'is-now' : undefined}>
            <span className="ck">{place === 0 ? <Icon name="check" size={14} /> : place === 1 && <span className="spin" />}</span>
            <div><b>{step}<span className="sr">: {t(place === 0 ? 'g.did' : place === 1 ? 'g.doing' : 'g.todo')}</span></b></div>
          </li>
        ))}
      </ol>
    </Sheet>
  );
}

const FACES = 5;

/** What a place of the suggestion holds. Pressing it shows the screen. */
function Holds({ name, entries, screen }: { name: string; entries: Entry[]; screen: number | null }) {
  const { t } = useTexts();
  const items = useApp((state) => state.items);
  const widgets = entries.filter((entry) => entry.type === 'item' && isWidget(items[entry.id]));
  const others = entries.filter((entry) => !widgets.includes(entry));
  const folders = others.filter(({ type }) => type === 'folder').length;
  const counts = [
    others.length > folders && t('ai.nIcons', { n: others.length - folders }),
    folders > 0 && t('ai.nFolders', { n: folders }),
    widgets.length > 0 && t('ai.nWidgets', { n: widgets.length }),
  ];
  return (
    <li>
      <button type="button" disabled={screen === null} onClick={() => { if (screen !== null) scrollToScreen(screen); }}>
        <b>{name}</b><span className="why-ics">{others.slice(0, FACES).map((entry) => <Face key={keyOf(entry)} entry={entry} />)}</span>
      </button>
      <p>{counts.filter(Boolean).join(', ')}</p>
    </li>
  );
}

function Ready() {
  const { t } = useTexts();
  const layout = useApp(({ home }) => home?.draft.layout);
  const q = useApp(({ home }) => home?.now.layout.pages.length ?? 0);
  const items = useApp((state) => state.items);
  const { before, summary } = useApp(({ suggestion }) => suggestion);
  const forgotten = useApp(useShallow(({ suggestion, items: known }) => suggestion.forgotten.map((id) => known[id]?.name ?? id)));
  if (!layout) return null;
  if (!before) {
    return (
      <Sheet
        label={t('nav.screens')} title={t('ai.sameT')} lead={summary || t('ai.sameS')}
        foot={<Button kind="ink" size="lg" icon="check" onClick={keepSuggestion}>{t('ai.ok')}</Button>}
      />
    );
  }
  const n = countApps(layout, items);
  const p = layout.pages.length;
  return (
    <Sheet
      label={t('nav.screens')} title={t('ai.pT')} lead={p === q ? t('ai.pSsame', { n, p }) : t('ai.pS', { n, p, q })}
      foot={(
        <>
          <Button kind="ink" size="lg" icon="check" onClick={keepSuggestion}>{t('ai.use')}</Button>
          <Button kind="ghost" size="lg" onClick={() => void dropSuggestion()}>{t('ai.drop')}</Button>
        </>
      )}
    >
      {summary && <Note icon="sparkle" title={t('ai.sum')}>{summary}</Note>}
      {forgotten.length > 0 && <Note icon="warning" tone="warn" title={t('ai.forgotT', { n: forgotten.length })}>{t('ai.forgotS', { a: forgotten.join(', ') })}</Note>}
      <ul className="why">
        <Holds name={t('g.dock')} entries={layout.dock} screen={null} />
        {layout.pages.map((entries, screen) => <Holds key={screen} name={t('g.screen', { n: screen + 1 })} entries={entries} screen={screen} />)}
      </ul>
      <p className="small">{t('ai.dragNote')}</p>
    </Sheet>
  );
}

/** The screens, for the person to arrange by hand or with a suggestion. */
export function ScreensStep() {
  const { state, by } = useApp(({ suggestion }) => suggestion);
  const making = useApp(({ maker }) => maker.view !== 'closed');
  const planned = useApp(({ maker }) => maker.view === 'lab' && maker.plan !== null);
  const suggesting = state === 'ready' || (state === 'thinking' && by === 'ai');
  if (making && !suggesting) return <>{planned ? <MakerStage /> : <main className="stage"><Board /></main>}<MakerSheet /></>;
  return (
    <>
      <main className="stage"><Board /></main>
      {/* The rules answer at once, and a sheet that comes and goes would only flicker. */}
      {state === 'ready' ? <Ready /> : state === 'thinking' && by === 'ai' ? <Thinking /> : <Ask />}
    </>
  );
}

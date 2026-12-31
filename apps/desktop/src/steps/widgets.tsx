import { useRef } from 'react';
import { useBox } from '../board/box';
import { smallFit } from '../board/fit';
import { ScreensRow } from '../board/mini';
import type { TextKey, Translator } from '../i18n';
import { AppIcon } from '../parts/app-icon';
import { Button, IconButton } from '../parts/button';
import { Choice, Select } from '../parts/choice';
import { cx } from '../parts/cx';
import { Note, PathLine, Section, Sheet } from '../parts/panel';
import { Typed } from '../parts/typed';
import type { WidgetView } from '../service/types';
import { itemKey } from '../state/layout';
import { go } from '../state/navigation';
import { type State, useApp, useTexts, WIDGET_LOOKS } from '../state/store';
import {
  addToDemo, answer, closeMaker, copyRequest, dropPlan, findNew, finishMaking, forgetNickname, nameWidget, openClaude, pickModel, planChange, request, rewrite,
  sameWidget, settleDoubt, showMaker, showWidget, titleOf, whereIs, writeChange,
} from '../state/widgets';
import { isAtLeast, isWidgetSize, modelOf, NEEDS, WIDGET_MODELS, WIDGET_SIZES } from '../widgets/models';
import { WidgetSketch } from '../widgets/sketch';
import { NeedIphone } from './need-iphone';
import { WidgetChecks } from './widget-checks';

/** The largest icon of the small screens, and what is around them in the stage. */
const SMALL = { icon: 34, around: 96 };

const isOpen = ({ link }: State) => link.type === 'open';
const isDemo = ({ home }: State) => home?.device.connection === 'simulated';

/** The way to the widgets, at the end of the sheet of the screens. */
export function WidgetsSection() {
  const { t } = useTexts();
  const n = useApp(({ home }) => home?.widgets.widgets.length ?? 0);
  const doubts = useApp(({ home }) => home?.widgets.doubts.length ?? 0);
  return (
    <Section className="ask" title={t('wg.title')}>
      <Button className="wide" icon="sparkle" onClick={() => { showMaker('models'); }}>{t('wg.make')}</Button>
      <Button className="wide" kind="ghost" icon="list-bullets" disabled={n === 0} onClick={() => { showMaker('list'); }}>{t('wg.see', { n })}</Button>
      {doubts > 0 && <Note icon="question" tone="warn">{t('wg.doubtsN', { n: doubts })}</Note>}
    </Section>
  );
}

function Problem() {
  const texts = useTexts();
  const problem = useApp(({ maker }) => maker.problem);
  return problem && <Note icon="warning" tone="danger" isAnswer>{texts.failure(problem)}</Note>;
}

const back = (view: Parameters<typeof showMaker>[0], text: string) => <Button kind="ghost" size="lg" onClick={() => { showMaker(view); }}>{text}</Button>;

/** 1. The gallery. */
function Models() {
  const { t } = useTexts();
  return (
    <Sheet label={t('nav.screens')} title={t('wg.modelsT')} lead={t('wg.modelsS')} foot={<Button kind="ghost" size="lg" onClick={closeMaker}>{t('g.cancel')}</Button>}>
      <ul className="wm-list">
        {WIDGET_MODELS.map(({ id, size }) => (
          <li key={id}>
            <button type="button" onClick={() => { pickModel(id); }}>
              <span className="wm-art"><WidgetSketch model={id} size={size} /></span>
              <span><b>{t(`wm.${id}`)}</b><i>{t(`wm.${id}.s`)}</i>{id !== 'blank' && <i>{t(`wz.${size}`)}</i>}</span>
            </button>
          </li>
        ))}
      </ul>
      <p className="small">{t('wg.promise')}</p>
    </Sheet>
  );
}

function Requirements() {
  const { t } = useTexts();
  const version = useApp(({ home }) => home?.device.iosVersion ?? null);
  const old = version !== null && !isAtLeast(version, NEEDS.ios);
  return <Note icon="info" tone={old ? 'warn' : 'plain'} title={old ? t('wg.oldIos', { a: version, b: NEEDS.ios }) : undefined}>{t('wg.needs', { a: NEEDS.ios })}</Note>;
}

/** 2. What the person wants, and the request that it makes. */
function Form() {
  const { t } = useTexts();
  const { model, answers, written } = useApp(({ maker }) => maker);
  const text = useApp(request);
  const spans = useApp(({ home, about }) => (home ?? about).grid.widgetSpans);
  const sizes = WIDGET_SIZES.filter((size) => spans[size]);
  // Without an idea there is nothing to ask for.
  const empty = written === null ? model === 'blank' && !answers.goal.trim() : !written.trim();
  const field = (key: 'goal' | 'sample' | 'action') => (
    <label className="lbl">
      <span>{t(`wf.${key}`)}</span>
      <textarea className="field" rows={2} placeholder={t(`wf.${key}Ph`)} value={answers[key]} onChange={({ target }) => { answer({ [key]: target.value }); }} />
    </label>
  );
  return (
    <Sheet
      label={t('nav.screens')} title={t(`wm.${model}`)} lead={t(`wm.${model}.s`)}
      foot={(
        <>
          <Button kind="ink" size="lg" icon="arrow-right" disabled={empty} onClick={() => { showMaker('claude'); }}>{t('wf.next')}</Button>
          {back('models', t('wf.back'))}
        </>
      )}
    >
      {isWidgetSize(answers.size) && <div className="wm-art is-alone"><WidgetSketch model={model} size={answers.size} /></div>}
      {modelOf(model).blanks.map((blank) => (
        <label key={blank} className="lbl">
          <span>{t(`wf.b.${blank}` as TextKey)}</span>
          <input className="field" type="text" value={answers.blanks[blank] ?? ''} onChange={({ target }) => { answer({ blanks: { ...answers.blanks, [blank]: target.value } }); }} />
        </label>
      ))}
      {field('goal')}
      <div className="lbl">
        <span>{t('wf.size')}</span>
        <Select className="is-field" label={t('wf.size')} value={answers.size} options={sizes.map((size) => [size, t(`wz.${size}`)])} onPick={(size) => { answer({ size }); }} />
        {answers.size === 'extraLarge' && <p className="small">{t('wf.xl', { a: NEEDS.extraLargeIos })}</p>}
      </div>
      <div className="lbl">
        <span>{t('wf.language')}</span>
        <Choice label={t('wf.language')} value={answers.language} options={[['pt-BR', 'Português'], ['en-US', 'English']]} onPick={(language) => { answer({ language }); }} />
      </div>
      <div className="lbl">
        <span>{t('wf.look')}</span>
        <Select className="is-field" label={t('wf.look')} value={answers.look} options={WIDGET_LOOKS.map((look) => [look, t(`wf.look.${look}`)])} onPick={(look) => { answer({ look }); }} />
      </div>
      {field('sample')}
      {field('action')}
      <div className="lbl">
        <span className="lbl-row">
          <label htmlFor="widget-request">{t('wf.request')}</label>
          {written !== null && <button type="button" className="link" onClick={() => { rewrite(null); }}>{t('wf.redo')}</button>}
        </span>
        <textarea id="widget-request" className="field is-request" rows={8} value={text} onChange={({ target }) => { rewrite(target.value); }} />
        <p className="small">{t(written === null ? 'wf.requestS' : 'wf.requestOwn')}</p>
      </div>
    </Sheet>
  );
}

/** 3. To Claude, with the request on the clipboard. */
function Claude() {
  const { t } = useTexts();
  const text = useApp(request);
  const copied = useApp(({ maker }) => maker.copied);
  const ready = useApp(isOpen);
  const field = useRef<HTMLTextAreaElement>(null);
  return (
    <Sheet
      label={t('nav.screens')} title={t('wg.claudeT')} lead={t('wg.claudeS')}
      foot={<><Button kind="ink" size="lg" icon="arrow-right" onClick={() => { showMaker('add'); }}>{t('wg.made')}</Button>{back('form', t('wg.edit'))}</>}
    >
      {!ready && <NeedIphone />}
      <Problem />
      <textarea ref={field} className="field is-request" rows={8} readOnly aria-label={t('wf.request')} value={text} />
      <div className="row">
        <Button icon={copied ? 'check' : 'copy-simple'} onClick={() => void copyRequest(field.current)}>{t(copied ? 'wg.copiedB' : 'wg.copy')}</Button>
        <Button icon="globe-simple" onClick={() => void openClaude()}>{t('wg.open')}</Button>
      </div>
      <Note icon="shield-check" tone="ok">{t('wg.private')}</Note>
      <Requirements />
    </Sheet>
  );
}

const HOW: TextKey[] = ['wg.h1', 'wg.h2', 'wg.h3', 'wg.h4'];

/** 4. On the iPhone, by the hand of the person. */
function Add() {
  const { t } = useTexts();
  const ready = useApp(isOpen);
  const demo = useApp(isDemo);
  const busy = useApp(({ maker }) => maker.busy);
  return (
    <Sheet
      label={t('nav.screens')} title={t('wg.addT')} lead={t('wg.addS')}
      foot={(
        <>
          <Button kind="ink" size="lg" icon="check" disabled={!ready || busy} onClick={() => void findNew()}>{t(busy ? 'wg.looking' : 'wg.added')}</Button>
          {back('claude', t('wg.backClaude'))}
        </>
      )}
    >
      {!ready && <NeedIphone />}
      <Problem />
      <ol className="wm-how">{HOW.map((key) => <li key={key}>{t(key)}{key === 'wg.h2' && <> <PathLine text={t('wg.h2p')} /></>}</li>)}</ol>
      <Note icon="hand-palm">{t('wg.permission')}</Note>
      {demo && <Note icon="flask" title={t('wg.demoT')}><Button size="sm" icon="plus" onClick={() => void addToDemo()}>{t('wg.demoAdd')}</Button></Note>}
    </Sheet>
  );
}

function NameField({ widget }: { widget: WidgetView }) {
  const { t } = useTexts();
  return (
    <div className="wg-name">
      <span aria-hidden="true">{t('wg.nick')}</span>
      <Typed label={t('wg.nickOf', { a: widget.app })} value={widget.nickname ?? ''} onSave={(text) => void nameWidget(widget, text)} />
    </div>
  );
}

/** One widget: what it is, where it is and the name of the person. */
function WidgetRow({ widget, isNew = false }: { widget: WidgetView; isNew?: boolean }) {
  const texts = useTexts();
  const { t } = texts;
  const where = useApp((state) => whereIs(state, widget.at, texts));
  const title = titleOf(widget, texts);
  const kind = widget.nickname ? (widget.claude ? t(`wg.claude.${widget.claude}`) : widget.app) : null;
  const size = isWidgetSize(widget.size) ? t(`wz.${widget.size}`) : t('wz.other');
  return (
    <li className={cx('wg-row', isNew && 'is-fresh')}>
      <AppIcon id={widget.icon} />
      <div>
        <b>{title}{isNew && <em>{t('wd.new')}</em>}</b>
        <span>{[kind, size, where].filter(Boolean).join(', ')}</span>
        {!widget.hasChoice && <span>{t('wg.noChoice')}</span>}
      </div>
      <IconButton icon="eye" label={t('wg.showA', { a: title })} onClick={() => { showWidget(widget.at); }} />
      <NameField widget={widget} />
    </li>
  );
}

/** 5 and 6. What came since, for the person to name it and take it to its place. */
function Found() {
  const { t } = useTexts();
  const widgets = useApp(({ home }) => home?.widgets.widgets);
  const { found, busy } = useApp(({ maker }) => maker);
  const changed = useApp(({ home }) => home?.draft.changed ?? false);
  const news = (widgets ?? []).filter(({ at }) => found?.new.some((one) => sameWidget(one, at)));
  const others = (widgets ?? []).filter(({ at }) => found?.changed.some((one) => sameWidget(one, at)));
  const again = <Button size="sm" icon="arrow-counter-clockwise" disabled={busy} onClick={() => void findNew()}>{t(busy ? 'wg.looking' : 'wg.again')}</Button>;
  const review = () => {
    finishMaking();
    go('write');
  };
  return (
    <Sheet
      label={t('nav.screens')} title={news.length ? t('wg.foundT', { n: news.length }) : t('wg.foundNone')} lead={t(news.length ? 'wg.foundS' : 'wg.foundNoneS')}
      foot={(
        <>
          {news.length > 0 && <Button kind="ink" size="lg" icon="arrow-right" disabled={!changed} onClick={review}>{t('scr.next')}</Button>}
          {news.length > 0 ? <Button kind="ghost" size="lg" onClick={finishMaking}>{t('wg.done')}</Button> : back('add', t('wg.backAdd'))}
        </>
      )}
    >
      <Problem />
      {news.length > 0 && <ul className="wg-list">{news.map((widget) => <WidgetRow key={`${widget.at.item} ${widget.at.member ?? ''}`} widget={widget} isNew />)}</ul>}
      {others.length > 0 && (
        <Section title={t('wg.changedT', { n: others.length })}>
          <ul className="wg-list">{others.map((widget) => <WidgetRow key={`${widget.at.item} ${widget.at.member ?? ''}`} widget={widget} />)}</ul>
        </Section>
      )}
      {news.length > 0 ? <p className="small">{t(changed ? 'wg.moved' : 'wg.move')}</p> : (
        <div className="row">{again}<Button size="sm" icon="list-bullets" onClick={() => { showMaker('list'); }}>{t('wg.pickOld')}</Button></div>
      )}
      {news.length > 0 && <div className="row">{again}</div>}
    </Sheet>
  );
}

/** Names that may be of more than one widget now. Only the person can tell. */
function Doubts() {
  const texts = useTexts();
  const { t } = texts;
  const state = useApp((now) => now);
  return state.home?.widgets.doubts.map(({ name, candidates }) => (
    <Note key={name} icon="question" tone="warn" title={t('wg.doubtT', { a: name })}>
      {t('wg.doubtS')}
      <div className="row">
        {candidates.map((at) => <Button key={`${at.item} ${at.member ?? ''}`} size="sm" onClick={() => void settleDoubt(at, name)}>{whereIs(state, at, texts)}</Button>)}
        <Button size="sm" kind="ghost" onClick={() => void forgetNickname(name)}>{t('wg.doubtNone')}</Button>
      </div>
    </Note>
  ));
}

/** Every widget of the screens, with the ones inside the stacks. */
function List() {
  const { t } = useTexts();
  const view = useApp(({ home }) => home?.widgets);
  const ready = useApp(isOpen);
  return (
    <Sheet
      label={t('nav.screens')} title={t('wg.listT')} lead={t('wg.listS')}
      foot={(
        <>
          <Button kind="ink" size="lg" icon="check" onClick={closeMaker}>{t('wg.done')}</Button>
          {view?.canChange && <Button kind="ghost" size="lg" icon="flask" disabled={!ready} onClick={() => { showMaker('lab'); }}>{t('wl.title')}</Button>}
        </>
      )}
    >
      {!ready && <NeedIphone />}
      <Doubts />
      <ul className="wg-list">{view?.widgets.map((widget) => <WidgetRow key={`${widget.at.item} ${widget.at.member ?? ''}`} widget={widget} />)}</ul>
      <p className="small">{t('wg.nickS')}</p>
    </Sheet>
  );
}

/** The widgets of each place of the screens: one that is alone, or those of a stack. */
function byPlace(widgets: readonly WidgetView[]): WidgetView[][] {
  const places = new Map<string, WidgetView[]>();
  for (const widget of widgets) places.set(widget.at.item, [...places.get(widget.at.item) ?? [], widget]);
  return [...places.values()];
}

const swapped = (count: number, place: number): number[] => {
  const order = Array.from({ length: count }, (_, index) => index);
  [order[place], order[place + 1]] = [place + 1, place];
  return order;
};

function StackBox({ members, texts }: { members: WidgetView[]; texts: Translator }) {
  const { t } = texts;
  const stack = members[0]?.at.item ?? '';
  return (
    <ol className="wl-stack">
      {members.map((widget, place) => {
        const a = titleOf(widget, texts);
        return (
          <li key={place}>
            <span>{a}</span>
            {place > 0 && <IconButton icon="caret-up" iconSize={15} label={t('wl.up', { a, i: place + 1 })} onClick={() => void planChange({ type: 'reorder', stack, order: swapped(members.length, place - 1) })} />}
            <IconButton icon="sign-out" iconSize={15} label={t('wl.out', { a, i: place + 1 })} onClick={() => void planChange({ type: 'separate', stack, member: place })} />
          </li>
        );
      })}
    </ol>
  );
}

/** What was only tried on the made-up iPhone: stacks and copies of a widget. */
function Lab() {
  const texts = useTexts();
  const { t } = texts;
  const state = useApp((now) => now);
  const { plan, busy, result } = state.maker;
  const changed = state.home?.draft.changed ?? false;
  if (plan) {
    return (
      <Sheet
        label={t('nav.screens')} title={t('wl.planT')} lead={t('wl.planS')}
        foot={(
          <>
            <Button kind="cable" size="lg" icon="usb" disabled={busy} onClick={() => void writeChange()}>{t(busy ? 'side.writing' : 'wl.write')}</Button>
            <Button kind="ghost" size="lg" disabled={busy} onClick={dropPlan}>{t('g.cancel')}</Button>
          </>
        )}
      >
        <Note icon="shield-check" tone="ok">{t('wl.copy')}</Note>
      </Sheet>
    );
  }
  const places = byPlace(state.home?.widgets.widgets ?? []);
  const alone = places.flatMap((members) => (members[0]?.at.member === null ? [members[0]] : []));
  return (
    <Sheet label={t('nav.screens')} title={t('wl.title')} lead={t('wl.sub')} foot={back('list', t('wl.back'))}>
      <Problem />
      {result && <WidgetChecks checks={result.aftermath.widgets} />}
      {changed && <Note icon="warning" tone="warn">{t('fail.widget.draftOpen')}</Note>}
      <fieldset className="wl-all" disabled={busy || changed}>
        <legend className="sr">{t('wl.title')}</legend>
        {places.map((members) => {
          const [widget] = members;
          if (!widget) return null;
          const { item, member } = widget.at;
          const a = titleOf(widget, texts);
          const onto = places.filter((other) => other[0] && other[0].at.item !== item && other[0].size === widget.size);
          return (
            <section key={item} aria-label={member === null ? a : t('wd.stack')}>
              <h3><b>{member === null ? a : t('wd.stack')}</b><span>{whereIs(state, { item, member: null }, texts)}</span></h3>
              {member !== null && <StackBox members={members} texts={texts} />}
              {alone.includes(widget) && (
                <div className="row">
                  <Button size="sm" icon="copy-simple" aria-label={t('wl.copyA', { a })} onClick={() => void planChange({ type: 'duplicate', widget: item })}>{t('wl.duplicate')}</Button>
                  {onto.length > 0 && (
                    <Select
                      className="wl-onto"
                      label={t('wl.ontoA', { a })} value=""
                      options={[['', t('wl.onto')], ...onto.flatMap(([other]) => (other ? [[other.at.item, `${other.at.member === null ? titleOf(other, texts) : t('wd.stack')}, ${whereIs(state, { item: other.at.item, member: null }, texts)}`] as const] : []))]}
                      onPick={(target) => { if (target) void planChange({ type: 'stack', widget: item, onto: target }); }}
                    />
                  )}
                </div>
              )}
            </section>
          );
        })}
      </fieldset>
      <p className="small">{t('wl.limits')}</p>
    </Sheet>
  );
}

/** How a change inside the widgets would leave the screens. */
export function MakerStage() {
  const { t } = useTexts();
  const plan = useApp(({ maker }) => maker.plan);
  const grid = useApp(({ home }) => home?.grid);
  const before = useApp(({ home }) => home?.now.layout);
  const [box, measure] = useBox();
  if (!plan || !grid) return <main className="stage" />;
  const { after } = plan;
  const known = new Set([...before?.dock ?? [], ...before?.pages.flat() ?? []].map(({ id }) => id));
  const marked = after.layout.pages.flat().filter(({ type, id }) => type === 'item' && !known.has(id)).map(({ id }) => itemKey(id));
  const fit = smallFit({ width: box.width - SMALL.around, height: box.height - SMALL.around }, after.layout.pages.length, grid, SMALL.icon);
  return (
    <main ref={measure} className="stage is-pad">
      <section className="cmp"><h2>{t('wl.planT')}</h2>{box.width > 0 && <ScreensRow screens={after} fit={fit} marked={marked} label={t('wl.planA', { p: after.layout.pages.length })} />}</section>
    </main>
  );
}

export function MakerSheet() {
  const view = useApp(({ maker }) => maker.view);
  switch (view) {
    case 'models': return <Models />;
    case 'form': return <Form />;
    case 'claude': return <Claude />;
    case 'add': return <Add />;
    case 'found': return <Found />;
    case 'list': return <List />;
    case 'lab': return <Lab />;
    default: return null;
  }
}

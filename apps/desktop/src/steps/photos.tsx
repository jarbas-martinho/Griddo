import { useEffect } from 'react';
import { useShallow } from 'zustand/react/shallow';
import type { Translator } from '../i18n';
import { Button } from '../parts/button';
import { Check, Select } from '../parts/choice';
import { cx } from '../parts/cx';
import { Icon } from '../parts/icon';
import { Details, Note, Section, Sheet } from '../parts/panel';
import { useSight } from '../parts/sight';
import { ServiceError } from '../service';
import type { MediaFormat, MediaGroup, MediaId, MediaKind, PhotosExported, PhotosStep as Step, PhotoView } from '../service/types';
import {
  analyze, clearFilter, exportPicked, filterBy, findRepeated, pick, pickedFiles, repeatedBytes, showPreview, shownPhotos, shownRepeated, stopPhotos,
} from '../state/photos';
import { patch, type PhotoTab, useApp, useTexts } from '../state/store';
import { NeedIphone } from './need-iphone';

const TABS: PhotoTab[] = ['all', 'repeated', 'videos', 'screenshots'];
const KINDS: MediaKind[] = ['photo', 'video', 'adjustments', 'unknown'];
const FORMATS: MediaFormat[] = ['jpeg', 'heic', 'png', 'gif', 'webp', 'raw', 'mov', 'mp4', 'adjustments', 'other'];
/** The smallest sizes to choose from, in megabytes. */
const LEAST = [0, 1, 10, 100, 1000];
/** How many names show before the rest is counted. */
const SOME = 5;

/** The day and the hour as the camera wrote them, wherever it was. */
const dayOf = ({ taken }: PhotoView, { t, language }: Translator): string =>
  taken === null ? t('ph.noDate') : new Date(taken).toLocaleString(language, { dateStyle: 'medium', timeStyle: 'short' });

interface TileProps { file: PhotoView; group: MediaGroup | undefined; picked: boolean }

function Tile({ file, group, picked }: TileProps) {
  const texts = useTexts();
  const { t, size } = texts;
  const { id, name, format, kind, bytes, seconds, screenshot, whole } = file;
  const preview = useApp(({ photos }) => photos.previews[id]);
  const [seen, watch] = useSight();
  useEffect(() => {
    if (seen && file.preview && preview === undefined) void showPreview(id);
  }, [seen, file.preview, preview, id]);
  const tags = [
    screenshot && t('ph.tag.screenshot'),
    group && t(group.incomplete ? `ph.half.${group.kind}` : `ph.tag.${group.kind}`),
    !whole && t('ph.tag.broken'),
  ].filter((tag) => tag !== false && tag !== undefined);
  return (
    <label ref={watch} className={cx('ph-tile', picked && 'is-on')}>
      <input type="checkbox" checked={picked} onChange={({ target }) => { pick([id], target.checked); }} />
      <span className="ph-pic">
        {preview ? <img src={preview} alt="" draggable={false} /> : <span className="ph-none"><Icon name={kind === 'video' ? 'video-camera' : 'image'} size={24} />{(!file.preview || preview === null) && t('ph.noPreview')}</span>}
        <span className="check-box"><Icon name="check" size={13} /></span>
        {seconds !== null && <i>{t('ph.seconds', { n: Math.round(seconds) })}</i>}
      </span>
      <span className="ph-name"><b>{name}</b><span>{[t(`ph.f.${format}`), size(bytes)].join(', ')}</span><span>{dayOf(file, texts)}</span>
        {tags.length > 0 && <em>{tags.join(', ')}</em>}
      </span>
    </label>
  );
}

const groupsById = (groups: readonly MediaGroup[]) => new Map(groups.flatMap((group) => group.members.map((id) => [id, group] as const)));

function Filters() {
  const { t } = useTexts();
  const filter = useApp(({ photos }) => photos.filter);
  const formats = useApp(useShallow(({ photos }) => FORMATS.filter((format) => photos.view?.files.some((file) => file.format === format))));
  return (
    <Details title={t('ph.filters')}>
      <div className="ph-filters">
        <label className="lbl"><span>{t('ph.from')}</span><input className="field" type="date" value={filter.from} max={filter.to || undefined} onChange={({ target }) => { filterBy({ from: target.value }); }} /></label>
        <label className="lbl"><span>{t('ph.to')}</span><input className="field" type="date" value={filter.to} min={filter.from || undefined} onChange={({ target }) => { filterBy({ to: target.value }); }} /></label>
        <div className="lbl"><span>{t('ph.kind')}</span><Select className="is-field" label={t('ph.kind')} value={filter.kind} options={[['all', t('ph.any')], ...KINDS.map((kind) => [kind, t(`ph.k.${kind}`)] as const)]} onPick={(kind) => { filterBy({ kind }); }} /></div>
        <div className="lbl"><span>{t('ph.format')}</span><Select className="is-field" label={t('ph.format')} value={filter.format} options={[['all', t('ph.any')], ...formats.map((format) => [format, t(`ph.f.${format}`)] as const)]} onPick={(format) => { filterBy({ format }); }} /></div>
        <div className="lbl"><span>{t('ph.least')}</span><Select className="is-field" label={t('ph.least')} value={filter.least} options={LEAST.map((least) => [least, least ? t('ph.mb', { n: least }) : t('ph.any')] as const)} onPick={(least) => { filterBy({ least }); }} /></div>
        <Button size="sm" kind="ghost" onClick={clearFilter}>{t('ph.clear')}</Button>
      </div>
    </Details>
  );
}

function Library() {
  const texts = useTexts();
  const { t, size } = texts;
  const { view, tab, pages, picked } = useApp(({ photos }) => photos);
  const page = useApp(({ settings }) => settings.photos.page);
  const files = useApp(useShallow(shownPhotos));
  const repeated = useApp(useShallow(shownRepeated));
  if (!view) return null;
  const groups = groupsById(view.groups);
  const byId = new Map(view.files.map((file) => [file.id, file]));
  const tile = (file: PhotoView) => <Tile key={file.id} file={file} group={groups.get(file.id)} picked={picked.has(file.id)} />;
  const all = tab === 'repeated' ? repeated.flatMap(({ members }) => members) : files.map(({ id }) => id);
  const shown = pages * page;
  const count = tab === 'repeated' ? repeated.length : files.length;
  const allOn = all.length > 0 && all.every((id) => picked.has(id));
  return (
    <div className="paper ph-paper">
      <div className="chips" role="group" aria-label={t('ph.views')}>
        {TABS.map((id) => (
          <button key={id} type="button" className="chip" aria-pressed={tab === id} onClick={() => { patch('photos', { tab: id, pages: 1 }); }}>{t(`ph.t.${id}`)}</button>
        ))}
      </div>
      <Filters />
      {tab === 'repeated' && view.repeated === null ? (
        <div className="empty"><Icon name="copy-simple" size={30} /><h2>{t('ph.lookT')}</h2><p>{t('ph.lookS')}</p><Button icon="magnifying-glass" onClick={() => void findRepeated()}>{t('ph.look')}</Button></div>
      ) : count === 0 ? (
        <div className="empty"><Icon name="images" size={30} /><h2>{t(tab === 'repeated' ? 'ph.noneRepeated' : 'ph.none')}</h2></div>
      ) : (
        <>
          <div className="ph-bar">
            <Check on={allOn} mixed={!allOn && all.some((id) => picked.has(id))} onChange={(yes) => { pick(all, yes); }}>{t('ph.pickAll', { n: all.length })}</Check>
            {tab === 'repeated' && <Button size="sm" onClick={() => { pick(all, false); pick(repeated.flatMap(({ members }) => members.slice(0, 1)), true); }}>{t('ph.oneEach')}</Button>}
          </div>
          {tab === 'repeated'
            ? repeated.slice(0, shown).map(({ members, bytes }) => (
              <section key={members[0]} className="ph-group">
                <h2>{t('ph.same', { n: members.length })}<span>{t('ph.extra', { a: size(bytes * (members.length - 1)) })}</span></h2>
                <div className="ph-grid">{members.flatMap((id) => byId.get(id) ?? []).map(tile)}</div>
              </section>
            ))
            : <div className="ph-grid">{files.slice(0, shown).map(tile)}</div>}
          {count > shown && <Button className="ph-more" onClick={() => { patch('photos', { pages: pages + 1 }); }}>{t('ph.more', { a: shown, b: count })}</Button>}
        </>
      )}
    </div>
  );
}

/** How far the work is, in words and as a part of the whole. */
function progress(step: Step | null, { t, size }: Translator): { text: string; part: number | undefined } {
  if (!step) return { text: t('ph.starting'), part: undefined };
  if (step.type === 'exporting') {
    const { number, total, bytes, totalBytes } = step.progress;
    return { text: t('ph.exporting', { i: number, n: total, a: size(bytes), b: size(totalBytes) }), part: totalBytes ? bytes / totalBytes : undefined };
  }
  switch (step.step.type) {
    case 'listing': return { text: t('ph.listing'), part: undefined };
    case 'looking': return { text: t('ph.looking', { i: step.step.number, n: step.step.total, a: size(step.step.bytes) }), part: step.step.number / Math.max(step.step.total, 1) };
    case 'comparing': return { text: t('ph.comparing', { a: size(step.step.bytes), b: size(step.step.total) }), part: step.step.bytes / Math.max(step.step.total, 1) };
  }
}

function Working() {
  const texts = useTexts();
  const { t } = texts;
  const { doing, step, stopping } = useApp(({ photos }) => photos);
  const { text, part } = progress(step, texts);
  return (
    <Sheet
      label={t('nav.photos')} title={t(`ph.w.${doing ?? 'analyzing'}`)} lead={t('w.runS')}
      foot={<Button size="lg" kind="ghost" icon="stop-circle" disabled={stopping} onClick={stopPhotos}>{t(stopping ? 'ph.stopping' : 'ph.stop')}</Button>}
    >
      <div className="work"><progress aria-label={text} value={part} /><p>{text}</p></div>
      <p className="small">{t(doing === 'exporting' ? 'ph.stopExport' : 'ph.readOnly')}</p>
    </Sheet>
  );
}

function Names({ ids }: { ids: readonly MediaId[] }) {
  const { t } = useTexts();
  const files = useApp(({ photos }) => photos.view?.files);
  const names = ids.slice(0, SOME).map((id) => files?.find((file) => file.id === id)?.name ?? '');
  return <>{names.join(', ')}{ids.length > SOME && ` ${t('ph.andMore', { n: ids.length - SOME })}`}</>;
}

function Result({ result: { folder, exported, bytes, there, failed, left, stoppedBy, listFailed } }: { result: PhotosExported }) {
  const { t, size, failure } = useTexts();
  const why = (code: string) => failure(new ServiceError({ code, detail: '' }));
  const codes = [...new Set(failed.map(({ code }) => code))];
  const good = !failed.length && !left.length && !stoppedBy;
  return (
    <Section className="ph-result" title={t('ph.resultT')}>
      <Note icon={good ? 'check' : 'warning'} tone={good ? 'ok' : 'warn'} title={t('ph.checked', { n: exported.length, a: size(bytes) })} isAnswer>{t('ph.checkedS')}</Note>
      <dl className="facts">
        <div><dt>{t('ph.folder')}</dt><dd>{folder}</dd></div>
        <div><dt>{t('ph.there')}</dt><dd>{there.length}</dd></div>
        <div><dt>{t('ph.failed')}</dt><dd>{failed.length}</dd></div>
        {left.length > 0 && <div><dt>{t('ph.left')}</dt><dd>{left.length}</dd></div>}
      </dl>
      {stoppedBy && <Note icon="warning" tone="warn">{why(stoppedBy)}</Note>}
      {codes.map((code) => <Note key={code} icon="warning" tone="warn" title={why(code)}><Names ids={failed.filter((one) => one.code === code).map(({ id }) => id)} /></Note>)}
      {listFailed && <Note icon="warning" tone="warn">{t('ph.listFailed')}</Note>}
    </Section>
  );
}

function About() {
  const { t } = useTexts();
  return (
    <ul className="tips">
      <li>{t('ph.cloud')}</li>
      <li>{t('ph.readOnly')}</li>
      <li>{t('ph.location')}</li>
      <li>{t('ph.noAi')}</li>
    </ul>
  );
}

/** Before the first look. Nothing is read until the person asks. */
function Before() {
  const { t } = useTexts();
  const ready = useApp(({ link }) => link.type === 'open');
  const problem = useApp(({ photos }) => photos.problem);
  const { failure } = useTexts();
  return (
    <>
      <main className="stage"><div className="empty"><Icon name="images" size={34} /><h2>{t('ph.emptyT')}</h2><p>{t('ph.emptyS')}</p></div></main>
      <Sheet
        label={t('nav.photos')} title={t('ph.title')} lead={t('ph.sub')}
        foot={<Button kind="ink" size="lg" icon="images" disabled={!ready} onClick={() => void analyze()}>{t('ph.go')}</Button>}
      >
        {!ready && <NeedIphone />}
        {problem && <Note icon="warning" tone="danger" isAnswer>{failure(problem)}</Note>}
        <About />
      </Sheet>
    </>
  );
}

function Found() {
  const { t, size, failure } = useTexts();
  const { view, problem, result, picked, withTheRest, keepList } = useApp(({ photos }) => photos);
  const ready = useApp(({ link }) => link.type === 'open');
  const files = useApp(useShallow(pickedFiles));
  if (!view) return null;
  const total = view.files.reduce((sum, { bytes }) => sum + bytes, 0);
  const extra = files.length - picked.size;
  return (
    <Sheet
      label={t('nav.photos')} title={t('ph.title')} lead={t('ph.total', { n: view.files.length, a: size(total) })}
      foot={(
        <>
          <Button kind="ink" size="lg" icon="export" disabled={!ready || !files.length} onClick={() => void exportPicked()}>{t('ph.export', { n: files.length })}</Button>
          <Button kind="ghost" size="lg" icon="arrow-counter-clockwise" disabled={!ready} onClick={() => void analyze()}>{t('ph.again')}</Button>
        </>
      )}
    >
      {!ready && <NeedIphone />}
      {problem && <Note icon="warning" tone="danger" isAnswer>{failure(problem)}</Note>}
      {result && <Result result={result} />}
      {view.stoppedBy && <Note icon="warning" tone="warn" title={t('ph.partT')}>{failure(new ServiceError({ code: view.stoppedBy, detail: '' }))}</Note>}
      {view.unreadable > 0 && <Note icon="warning" tone="warn">{t('ph.unreadable', { n: view.unreadable })}</Note>}
      <dl className="facts">
        <div><dt>{t('ph.picked')}</dt><dd>{t('ph.pickedA', { n: files.length, a: size(files.reduce((sum, { bytes }) => sum + bytes, 0)) })}</dd></div>
        <div><dt>{t('ph.repeated')}</dt><dd>{view.repeated ? size(repeatedBytes(view.repeated)) : t('ph.notLooked')}</dd></div>
      </dl>
      <Check on={withTheRest} onChange={(on) => { patch('photos', { withTheRest: on }); }}><b>{t('ph.rest')}</b><span>{t('ph.restS')}{extra > 0 && ` ${t('ph.restN', { n: extra })}`}</span></Check>
      <Check on={keepList} onChange={(on) => { patch('photos', { keepList: on }); }}><b>{t('ph.list')}</b><span>{t('ph.listS')}</span></Check>
      <Details title={t('ph.know')}><About /><p className="small">{t('ph.free')}</p></Details>
    </Sheet>
  );
}

export function PhotosStep() {
  const { t } = useTexts();
  const doing = useApp(({ photos }) => photos.doing);
  const some = useApp(({ photos }) => photos.view !== null);
  if (!some && !doing) return <Before />;
  return (
    <>
      <main className="stage is-scroll" inert={doing !== null}>{some ? <Library /> : <div className="empty"><Icon name="images" size={34} /><p>{t('ph.wait')}</p></div>}</main>
      {doing ? <Working /> : <Found />}
    </>
  );
}

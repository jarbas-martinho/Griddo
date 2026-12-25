import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { describe, expect, test, vi } from 'vitest';
import { FakeService } from '../test/fake';
import { AppIcon } from './app-icon';
import { Button, IconButton } from './button';
import { Check, Choice, Select, Switch } from './choice';
import { Dialog } from './dialog';
import { Details, PathLine } from './panel';

describe('a choice between few', () => {
  const options = [['draft', 'Draft'], ['now', 'Today'], ['old', 'Old']] as const;

  test('says which one is chosen and is one stop for the Tab key', () => {
    render(<Choice label="View" value="now" options={options} onPick={vi.fn()} />);
    expect(screen.getByRole('radio', { name: 'Today' })).toBeChecked();
    expect(screen.getAllByRole('radio').map((radio) => radio.tabIndex)).toEqual([-1, 0, -1]);
  });

  test('walks with the arrows and goes around', async () => {
    const Case = () => {
      const [value, setValue] = useState<'draft' | 'now' | 'old'>('draft');
      return <Choice label="View" value={value} options={options} onPick={setValue} />;
    };
    render(<Case />);
    await userEvent.tab();
    await userEvent.keyboard('{ArrowRight}');
    expect(screen.getByRole('radio', { name: 'Today' })).toHaveFocus();
    await userEvent.keyboard('{ArrowLeft}{ArrowLeft}');
    expect(screen.getByRole('radio', { name: 'Old' })).toHaveFocus();
    expect(screen.getByRole('radio', { name: 'Old' })).toBeChecked();
  });
});

describe('a check box', () => {
  test('can stand for some of a group', async () => {
    const change = vi.fn();
    render(<Check on={false} mixed label="All" onChange={change} />);
    expect(screen.getByRole('checkbox', { name: 'All' })).toBePartiallyChecked();
    await userEvent.click(screen.getByRole('checkbox', { name: 'All' }));
    expect(change).toHaveBeenCalledWith(true);
  });
});

test('a switch says how it is', async () => {
  const change = vi.fn();
  render(<Switch on label="Less movement" onChange={change} />);
  await userEvent.click(screen.getByRole('switch', { name: 'Less movement', checked: true }));
  expect(change).toHaveBeenCalledWith(false);
});

test('a list to choose from gives the value that it was made with', async () => {
  const pick = vi.fn();
  render(<Select label="Weeks" value={3} options={[[2, 'two'], [3, 'three'], [4, 'four']]} onPick={pick} />);
  expect(screen.getByRole('combobox', { name: 'Weeks' })).toHaveDisplayValue('three');
  await userEvent.selectOptions(screen.getByRole('combobox'), 'four');
  expect(pick).toHaveBeenCalledWith(4);
});

test('buttons do not send forms, and the ones with only an icon have a name', () => {
  render(<><Button icon="check">Save</Button><IconButton icon="x" label="Close" on={false} /></>);
  expect(screen.getByRole('button', { name: 'Save' })).toHaveAttribute('type', 'button');
  expect(screen.getByRole('button', { name: 'Close', pressed: false })).toHaveAttribute('title', 'Close');
});

test('the second of two quick clicks only counts on the small buttons, which stay where they are', async () => {
  const go = vi.fn();
  const undo = vi.fn();
  render(<><Button onClick={go}>Next</Button><IconButton icon="arrow-u-up-left" label="Undo" onClick={undo} /></>);
  await userEvent.dblClick(screen.getByRole('button', { name: 'Next' }));
  await userEvent.dblClick(screen.getByRole('button', { name: 'Undo' }));
  expect(go).toHaveBeenCalledOnce();
  expect(undo).toHaveBeenCalledTimes(2);
});

test('details open and close', async () => {
  render(<Details title="Help">Try another cable</Details>);
  expect(screen.queryByText('Try another cable')).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Help', expanded: false }));
  expect(screen.getByText('Try another cable')).toBeVisible();
});

test('a path on the iPhone reads as one sentence', () => {
  render(<PathLine text="Settings > General" />);
  expect(screen.getByText('Settings').parentElement).toHaveTextContent('Settings, General');
});

test('an icon that was not read yet leaves its place, and says nothing to a screen reader', async () => {
  new FakeService({ icon: 'data:image/png;base64,AQID' });
  const { container } = render(<AppIcon id="com.example.parts" />);
  expect(container.querySelector('.app-ico')).toHaveAttribute('aria-hidden', 'true');
  await vi.waitFor(() => { expect(container.querySelector('img.app-ico')).toHaveAttribute('src', 'data:image/png;base64,AQID'); });
  expect(container.querySelector('img')).toHaveAttribute('alt', '');
});

describe('a dialog', () => {
  const Case = ({ onClose = vi.fn(), safe = false }) => (
    <Dialog title="Remove?" onClose={onClose} foot={<><button type="button">Cancel</button><button type="button" data-autofocus={safe || undefined}>Go</button></>}>
      <input aria-label="Name" />
      <button type="button" disabled>Later</button>
    </Dialog>
  );

  test('takes the focus, keeps it inside and gives it back', async () => {
    const before = document.body.appendChild(document.createElement('button'));
    before.focus();
    const { unmount } = render(<Case />);
    expect(screen.getByLabelText('Name')).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(screen.getByRole('button', { name: 'Go' })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByLabelText('Name')).toHaveFocus();
    unmount();
    expect(before).toHaveFocus();
    before.remove();
  });

  test('closes with Esc also after the button with the focus went away', async () => {
    const close = vi.fn();
    render(<Case onClose={close} />);
    act(() => { if (document.activeElement instanceof HTMLElement) document.activeElement.blur(); });
    expect(document.body).toHaveFocus();
    await userEvent.keyboard('{Escape}');
    expect(close).toHaveBeenCalledOnce();
  });

  test('keeps the focus when the button that has it turns off', async () => {
    const Busy = () => {
      const [busy, setBusy] = useState(false);
      return <Dialog title="Test" onClose={vi.fn()} foot={<button type="button" disabled={busy} onClick={() => { setBusy(true); }}>Go</button>}><p>Text</p></Dialog>;
    };
    render(<Busy />);
    await userEvent.click(screen.getByRole('button', { name: 'Go' }));
    expect(screen.getByRole('dialog')).toHaveFocus();
  });

  test('starts on the option that is chosen, and not on the first of the group', () => {
    render(
      <Dialog title="Which?" onClose={vi.fn()} foot={null}>
        <button type="button" role="radio" aria-checked="false" tabIndex={-1}>One</button>
        <button type="button" role="radio" aria-checked="true">Two</button>
      </Dialog>,
    );
    expect(screen.getByRole('radio', { name: 'Two' })).toHaveFocus();
  });

  test('takes the keyboard to a long text too, which only scrolls from inside', async () => {
    render(<Dialog title="Rules" onClose={vi.fn()} foot={<button type="button" data-autofocus>Close</button>}><pre role="region" aria-label="All of them" tabIndex={0}>One</pre></Dialog>);
    const [text, close] = [screen.getByRole('region'), screen.getByRole('button')];
    expect(close).toHaveFocus();
    await userEvent.tab();
    expect(text).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(close).toHaveFocus();
  });

  test('may start on another button', () => {
    render(<Case safe />);
    expect(screen.getByRole('button', { name: 'Go' })).toHaveFocus();
  });

  test('closes with Esc and with a click outside, but not with one inside', async () => {
    const close = vi.fn();
    const { container } = render(<Case onClose={close} />);
    await userEvent.click(screen.getByRole('heading', { name: 'Remove?' }));
    expect(close).not.toHaveBeenCalled();
    await userEvent.keyboard('{Escape}');
    expect(close).toHaveBeenCalledTimes(1);
    await userEvent.click(container.querySelector('.scrim') ?? document.body);
    expect(close).toHaveBeenCalledTimes(2);
  });
});

// Installs the program that was just built, opens it and waits until its page talks to it, once for
// each installer that this system takes.
//
//   node scripts/open-installed.mjs <folder with the installers> <folder for what it saw>
//
// Only for a computer that can be thrown away, like the ones of GitHub: it installs Griddo for real,
// erases its logs and leaves it there. Nobody here has the three systems at home, so what was on
// the screen stays in the second folder, and also goes to the log, small, for who can only read that.

import { execFileSync, spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, resolve } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';

/** The first time, the system also has to get its browser ready. */
const LONGEST_WAIT = 90_000;
/** What the page still has to draw after its first request. These computers have no graphics card. */
const TIME_TO_DRAW = 10_000;
/** Something that the page asks as soon as it opens. The answer does not matter: no iPhone is here. */
const FIRST_REQUEST = 'request="Devices"';
const SMALL_WIDTH = 900;

if (!process.env.CI) throw new Error('This installs Griddo and erases its logs. Set CI=1 if that is fine here.');
const [installers, seen] = process.argv.slice(2).map((folder) => resolve(folder));
if (!installers || !seen) throw new Error('Say where the installers are and where to put what was seen.');
const conf = join(import.meta.dirname, '../apps/desktop/src-tauri/tauri.conf.json');
const { identifier, mainBinaryName, productName } = JSON.parse(readFileSync(conf, 'utf8'));

const run = (program, ...options) => execFileSync(program, options, { stdio: 'inherit' });
const start = (program, options = [], env = {}) => spawn(program, options, { env: { ...process.env, ...env }, stdio: 'inherit' });

const installer = (kind, ending) => {
  const folder = join(installers, kind);
  const file = readdirSync(folder).find((name) => name.endsWith(ending));
  if (!file) throw new Error(`there is no ${ending} in ${folder}`);
  return join(folder, file);
};

const dataOnLinux = join(process.env.XDG_DATA_HOME ?? join(homedir(), '.local/share'), identifier);
const onWindows = (folder) => join(folder ?? '', productName, `${mainBinaryName}.exe`);
const PICTURE_OF_WINDOWS = `
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $screen = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $picture = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
  [System.Drawing.Graphics]::FromImage($picture).CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
  $picture.Save($env:PICTURE)
  $small = New-Object System.Drawing.Bitmap $picture, ${SMALL_WIDTH}, ([int](${SMALL_WIDTH} * $screen.Height / $screen.Width))
  $small.Save($env:SMALL, [System.Drawing.Imaging.ImageFormat]::Jpeg)
`;

const SYSTEMS = {
  linux: {
    ways: {
      deb: {
        install: () => run('sudo', 'apt-get', 'install', '-y', installer('deb', '.deb')),
        open: () => start(mainBinaryName),
      },
      // It runs from its own file. Without the variable it needs FUSE, which not every system has.
      appimage: {
        install: () => run('chmod', '+x', installer('appimage', '.AppImage')),
        open: () => start(installer('appimage', '.AppImage'), [], { APPIMAGE_EXTRACT_AND_RUN: '1' }),
      },
    },
    copies: dataOnLinux,
    logs: join(dataOnLinux, 'logs'),
    look: (picture, small) => {
      run('import', '-window', 'root', picture);
      run('convert', picture, '-resize', `${SMALL_WIDTH}x`, '-quality', '60', small);
    },
  },
  darwin: {
    ways: {
      dmg: {
        install: () => {
          const disk = join(seen, 'disk');
          run('hdiutil', 'attach', '-nobrowse', '-mountpoint', disk, installer('dmg', '.dmg'));
          run('cp', '-R', join(disk, `${productName}.app`), '/Applications/');
          run('hdiutil', 'detach', disk);
        },
        // As from the Finder, and it only ends when the program does.
        open: () => start('open', ['-W', `/Applications/${productName}.app`]),
      },
    },
    copies: join(homedir(), 'Library/Application Support', identifier),
    logs: join(homedir(), 'Library/Logs', identifier),
    look: (picture, small) => {
      run('screencapture', '-x', picture);
      run('sips', '--resampleWidth', `${SMALL_WIDTH}`, '-s', 'format', 'jpeg', '-s', 'formatOptions', '60', picture, '--out', small);
    },
  },
  win32: {
    ways: {
      // This one first: after the other, it would go to the same folder.
      msi: {
        install: () => run('msiexec', '/i', installer('msi', 'en-US.msi'), '/qn'),
        open: () => start(onWindows(process.env.ProgramFiles)),
      },
      nsis: {
        install: () => run(installer('nsis', '.exe'), '/S'),
        open: () => start(onWindows(process.env.LOCALAPPDATA)),
      },
    },
    logs: join(process.env.LOCALAPPDATA ?? '', identifier, 'logs'),
    look: (picture, small) => execFileSync('powershell', ['-NoProfile', '-Command', PICTURE_OF_WINDOWS], {
      env: { ...process.env, PICTURE: picture, SMALL: small },
      stdio: 'inherit',
    }),
  },
};

const system = SYSTEMS[process.platform];
if (!system) throw new Error(`Griddo is not made for ${process.platform}.`);
const log = join(system.logs, `${mainBinaryName}.log`);
const written = () => (existsSync(log) ? readFileSync(log, 'utf8') : '');

const show = (title, text) => { console.log(`::group::${title}\n${text}\n::endgroup::`); };

/** Windows has no such thing: there, the folder of a person is already closed to the others. */
function checkWhoCanOpen(folder) {
  const mode = statSync(folder).mode & 0o777;
  if (mode & 0o077) throw new Error(`others can open the folder of the copies: ${mode.toString(8)}`);
}

async function check(name, { install, open }) {
  rmSync(system.logs, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
  install();
  const griddo = open();
  let ended;
  const end = new Promise((done) => {
    griddo.once('error', (error) => { ended = error.message; done(); });
    griddo.once('exit', (code, signal) => { ended = `it ended with ${signal ?? code}`; done(); });
  });

  const limit = Date.now() + LONGEST_WAIT;
  while (!ended && !written().includes(FIRST_REQUEST) && Date.now() < limit) await wait(500);
  const talked = written().includes(FIRST_REQUEST);
  await Promise.race([wait(TIME_TO_DRAW), end]);

  const [picture, small] = ['.png', '.jpg'].map((ending) => join(seen, name + ending));
  system.look(picture, small);
  if (existsSync(log)) copyFileSync(log, join(seen, `${name}.log`));
  show(`${name}: what the program wrote`, written() || 'Nothing.');
  show(`${name}: the screen, as a JPEG in base64`, readFileSync(small, 'base64').replace(/.{200}/g, '$&\n'));

  if (ended) throw new Error(`it did not stay open: ${ended}`);
  if (!talked) throw new Error('the page never talked to the program');
  if (system.copies) checkWhoCanOpen(system.copies);
  griddo.kill();
  await Promise.race([wait(TIME_TO_DRAW), end]);
}

mkdirSync(seen, { recursive: true });
let failed = false;
for (const [name, way] of Object.entries(system.ways)) {
  try {
    await check(name, way);
    console.log(`${name}: Griddo opened, and its page talks to it.`);
  } catch (error) {
    failed = true;
    console.log(`::error::${name}: ${error.message}`);
  }
}
// On macOS, leaving at once would cut what is still on its way to a log this long.
await new Promise((done) => { process.stdout.write('', done); });
process.exit(failed ? 1 : 0);

import { createRoot } from 'react-dom/client';
import { onBrowserMenu } from './frame/clicks';
import { connectBridge } from './service';
import { browserBridge } from './service/browser';
import { isTauri, tauriBridge } from './service/tauri';
import { start } from './start';
import './styles/font.css';
import './styles/tokens.css';
import './styles/app.css';
import './styles/griddo.css';

const root = document.getElementById('root');
if (!root) throw new Error('index.html has no place for the interface');
if (isTauri()) {
  connectBridge(tauriBridge());
  window.addEventListener('contextmenu', onBrowserMenu);
} else {
  connectBridge(browserBridge(new URLSearchParams(location.search).get('desk') ?? 'main'));
}
void start(createRoot(root));

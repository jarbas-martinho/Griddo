import { createRoot } from 'react-dom/client';
import { connectBridge } from './service';
import { browserBridge } from './service/browser';
import { start } from './start';
import './styles/font.css';
import './styles/tokens.css';
import './styles/app.css';
import './styles/griddo.css';

const root = document.getElementById('root');
if (!root) throw new Error('index.html has no place for the interface');
connectBridge(browserBridge(new URLSearchParams(location.search).get('desk') ?? 'main'));
void start(createRoot(root));

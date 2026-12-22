import { intake, kept } from './window.js';

intake({
  take(text) {
    kept.set('note', text);
    kept.set('copy.mode', 'read');
    location.href = '/tools/copy-markdown';
  },
});

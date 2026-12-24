import { intake, kept } from './window.js';

intake({
  take(text) {
    kept.set('note', text);
    kept.drop('copy.mode');
    location.href = '/tools/copy-markdown';
  },
});

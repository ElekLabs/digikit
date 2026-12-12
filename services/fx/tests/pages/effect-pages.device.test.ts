import { effectPagesSuite } from './effect-pages-suite.ts';

// The page flow on every device, on the link responder. The PCM legs are `effect-pages-pcm-free` and `effect-pages-pcm-removal`.
effectPagesSuite({ legs: [{ name: 'pages', dsp: 'link' }] });

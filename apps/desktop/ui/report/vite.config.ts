// `dsp-report`: writes ui/dist-report/index.html.
import { defineConfig } from 'vite';
import { reportConfig } from './build.ts';

export default defineConfig(reportConfig(true));

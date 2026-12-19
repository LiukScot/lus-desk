import { mount } from 'svelte';

import './app.css';
import App from './App.svelte';
import { language } from './lib/i18n';

document.documentElement.lang = language;

const target = document.getElementById('app');
if (!target) throw new Error('index.html has no #app');
mount(App, { target });

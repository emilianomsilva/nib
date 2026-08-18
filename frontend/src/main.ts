import { mount } from 'svelte';
import App from './app/App.svelte';
import './design/tokens.css';
import './design/base.css';
import './design/layout.css';
import './design/themes.css';

const target = document.getElementById('app');
if (!target) throw new Error('Toth UI mount point #app is missing');

mount(App, { target });

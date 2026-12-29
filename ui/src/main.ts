import '@fontsource-variable/funnel-display';
import '@fontsource-variable/funnel-sans';
import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';
import { SampleSource } from './data/sample';
import { buildTown } from './data/town';
import { Session } from './session.svelte';

const session = new Session(new SampleSource(), buildTown());

export default mount(App, { target: document.getElementById('app')!, props: { session } });

import { h } from '../components/dom.js';
import { emptyState } from '../components/states.js';

export default async function mount(host) {
  host.append(emptyState({
    title: 'No instances yet',
    body: 'Vanilla, loader and Horizon instances will live here. Instance creation and launching arrive in milestone M2.',
    action: h('button', { class: 'btn btn-primary', disabled: true, title: 'Available in M2' }, 'New instance'),
  }));
}

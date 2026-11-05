// A Horizon instance's build channel, shown the same way everywhere.
import { badge } from './ui.js';
import { t } from '../i18n.js';

export const channelName = (channel) => t(channel === 'native' ? 'channel.native' : 'channel.nightly');
export const channelBadge = (channel) => badge(channelName(channel), channel === 'native' ? 'native' : 'nightly');

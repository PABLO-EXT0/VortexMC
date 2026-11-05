// New-instance and import flows are heavy and rarely used: their code loads on the first click, not at start-up.
export const newInstanceDialog = (...a) => import('./new.js').then((m) => m.newInstanceDialog(...a));
export const importFromFile = (...a) => import('../modpacks/flow.js').then((m) => m.importFromFile(...a));
export const importInstanceZip = (...a) => import('../modpacks/flow.js').then((m) => m.importInstanceZip(...a));
export const importWizard = (...a) => import('./importwizard.js').then((m) => m.importWizard(...a));

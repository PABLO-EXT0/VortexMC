// What the Home page shows about the launcher itself. Local text only: nothing here is fetched.
// Keep CHANGELOG short (newest first) and write TIPS only about things that exist.
export const CHANGELOG = [
  { version: '0.1.0', items: [
    'A Home page with your last instance, what is running and your Horizon status.',
    'A first-run setup and a notification center for finished downloads, updates and crashes.',
    'A checker that looks for broken mods and missing files before every launch.',
  ] },
];

export const TIPS = [
  'Press Ctrl+K to jump to any page or instance, or to start the game.',
  'Press Ctrl+, to open Settings from anywhere.',
  'A colored dot on a Play button means the checker found something. Open the instance to see what.',
  'New instance > Fast adds performance mods and a memory setting that fits your computer.',
  'Back up a world from the instance page before you try a big mod.',
  'Turn on Rich Presence in Settings > Launcher to show what you play on Discord.',
  'Dropping a mod in by hand works, but only mods from Discover can be updated from here.',
];

export const changelogFor = (version) => CHANGELOG.find((c) => version.startsWith(c.version)) ?? CHANGELOG[0];

// The same tip all day, a new one tomorrow.
export const tipOfTheDay = (date = new Date()) => TIPS[Math.floor(date.getTime() / 86400000) % TIPS.length];

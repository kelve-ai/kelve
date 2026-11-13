// Every state of every screen, drawn from the example with no server: the
// states gallery shows them side by side, and the screenshot tests compare each
// with how it looked.

export type State = {
  /** A name for its screenshots: `settings-model`. */
  name: string
  /** What it shows, in a few words. */
  title: string
  /** The example's address for it. */
  path: string
  /** Also drawn at a phone's width. */
  phone?: boolean
}

export function states(): State[] {
  return [
    { name: 'home', title: 'Home, while kelve 0.2.0 is being built: one line', path: '#/example/home', phone: true },
    { name: 'settings-agent', title: 'Settings: agents, those connected, and how to connect another', path: '#/example/settings/agent', phone: true },
    { name: 'settings-model', title: 'Settings: kelve’s model, a key kept and the model chosen', path: '#/example/settings/model', phone: true },
    { name: 'settings-model-no-key', title: 'Settings: kelve’s model with no key, and the key written in the page', path: '#/example/settings/model?as=no-key' },
    { name: 'settings-appearance', title: 'Settings: appearance, light, dark or as your system has it', path: '#/example/settings/appearance' },
    { name: 'settings-privacy', title: 'Settings: privacy, what leaves and deleting everything', path: '#/example/settings/privacy' },
    { name: 'settings-about', title: 'Settings: about, this kelve and where its docs are', path: '#/example/settings/about' },
    { name: 'settings-about-update', title: 'Settings: about, with a newer kelve out', path: '#/example/settings/about?as=update' },
    { name: 'kit', title: 'Controls: buttons, choices and something to copy', path: '#/example/kit', phone: true },
    { name: 'kit-toast', title: 'Controls: a toast', path: '#/example/kit?as=toast' },
  ]
}

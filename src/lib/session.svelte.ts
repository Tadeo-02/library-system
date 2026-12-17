/** The app lock, shared with the pages: a hidden page must not react to keys while the app is locked. */
export const session = $state({ locked: true });

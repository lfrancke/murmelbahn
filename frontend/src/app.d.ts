// See https://svelte.dev/docs/kit/types#app.d.ts
// for information about these interfaces
declare global {
  namespace App {
    // interface Error {}
    interface Locals {
      lang: import('$lib/i18n/lang').Lang;
    }
    // interface PageData {}
    interface PageState {
      /** The build mode is open over the page; going back closes it. */
      building?: boolean;
    }
    // interface Platform {}
  }
}

export {};

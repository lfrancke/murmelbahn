# sv

Everything you need to build a Svelte project, powered by [`sv`](https://github.com/sveltejs/cli).

## Creating a project

If you're seeing this, you've probably already done this step. Congrats!

```sh
# create a new project
npx sv create my-app
```

To recreate this project with the same configuration:

```sh
# recreate this project
npx sv@0.16.1 create --template minimal --types ts --install npm frontend
```

## Developing

Once you've created a project and installed dependencies with `npm install` (or `pnpm install` or `yarn`), start a development server:

```sh
npm run dev

# or start the server and open the app in a new browser tab
npm run dev -- --open
```

## Building

To create a production version of your app:

```sh
npm run build
```

You can preview the production build with `npm run preview`.

> To deploy your app, you may need to install an [adapter](https://svelte.dev/docs/kit/adapters) for your target environment.

## Browser smoke tests

`npm run e2e` renders the main pages with the built server (run `npm run build` first) against the fixture API answers in `e2e/fixtures/`, opens them in Chrome and checks what a visitor sees: the home model is drawn, course pages describe the simulation result, build steps draw and step forward, "What can I build?" counts buildable courses, and the generator shows a suggestion.
Every page is also checked for console errors and sideways scrolling at 390 and 1440 pixels.

Chrome is taken from `CHROME_PATH` (default `/opt/google/chrome/chrome`).
WebGL comes from SwiftShader, so no GPU is needed, but on a machine with a display set `DISPLAY=` for the run.

The fixtures are courses made by our own generator (`cargo run -p murmelbahn-lib --example generate`, then the `scene` and `bom` examples), not saved courses from the app.

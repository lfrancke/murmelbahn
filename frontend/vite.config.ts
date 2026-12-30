import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vitest/config';
import { sveltekit } from '@sveltejs/kit/vite';

export default defineConfig({
  plugins: [tailwindcss(), sveltekit()],
  environments: {
    client: {
      build: {
        rolldownOptions: {
          output: {
            // One file for what pages share, instead of dozens of small ones.
            // To the server, any file costs about as much as a finished page.
            codeSplitting: {
              groups: [
                {
                  // The 3D library stays apart, for the pages without a 3D view.
                  name: (id) => (/node_modules\/three\//.test(id) ? null : 'shared'),
                  minShareCount: 2
                }
              ]
            }
          }
        }
      }
    }
  },
  test: {
    include: ['src/**/*.{test,spec}.{js,ts}']
  }
});

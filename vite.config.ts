/// <reference types="vitest/config" />
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

export default defineConfig({
	// Tauri expects a fixed port and its own console output.
	clearScreen: false,
	server: { port: 5173, strictPort: true },
	test: {
		include: ['src/**/*.spec.ts', 'desktop/**/*.spec.js'],
		coverage: { provider: 'v8', reporter: ['text', 'lcov'], include: ['src/lib/**/*.ts'] }
	},
	plugins: [
		sveltekit({
			compilerOptions: {
				// Force runes mode for the project, except for libraries. Can be removed in svelte 6.
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},

			// Static SPA bundled into the Tauri app.
			adapter: adapter({ fallback: 'index.html' })
		})
	]
});

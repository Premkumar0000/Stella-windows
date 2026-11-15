import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vitest/config';

// Tauri serves the built files locally; the app is a single-page app with no server rendering.
export default defineConfig({
	plugins: [
		sveltekit({
			adapter: adapter({ fallback: 'index.html' })
		})
	],
	clearScreen: false,
	server: {
		port: 5173,
		strictPort: true,
		host: 'localhost'
	},
	envPrefix: ['VITE_', 'TAURI_ENV_'],
	build: {
		// WebView2 (Windows 10+) and WKWebView on macOS 10.15+
		target: ['es2021', 'chrome105', 'safari13'],
		sourcemap: false
	},
	test: {
		include: ['src/**/*.test.ts', 'tests/unit/**/*.test.ts']
	}
});

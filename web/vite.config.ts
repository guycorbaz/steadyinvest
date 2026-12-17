import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vitest/config';

// The server to use with `npm run dev`. Start it with
// STEADYINVEST_PUBLIC_ADDRESS=http://localhost:5173, or it refuses every change.
const server = process.env.STEADYINVEST_DEV_SERVER ?? 'http://127.0.0.1:8080';

export default defineConfig({
	plugins: [
		tailwindcss(),
		sveltekit({
			// One page for every address: the Rust server serves the files.
			adapter: adapter({ fallback: 'index.html' }),
			csp: {
				mode: 'hash',
				directives: {
					'default-src': ['self'],
					'script-src': ['self'],
					// SvelteKit places a style attribute on its announcer for screen readers.
					'style-src': ['self', 'unsafe-inline'],
					'img-src': ['self', 'data:'],
					'object-src': ['none'],
					'base-uri': ['none'],
					'form-action': ['self']
				}
			}
		})
	],
	server: {
		// The catalogue is shared with the server and lies outside this folder.
		fs: { allow: ['..'] },
		proxy: { '/app': server, '/health': server }
	},
	test: { include: ['tests/unit/**/*.test.ts'] }
});

import { defineConfig } from '@playwright/test';

// `docker/test-image.sh` starts an empty installation and gives its address and setup code.
export default defineConfig({
	testDir: 'tests/browser',
	workers: 1,
	fullyParallel: false,
	forbidOnly: true,
	use: { baseURL: process.env.STEADYINVEST_URL, browserName: 'chromium', locale: 'fr-CH' }
});

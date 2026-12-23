// The state that a navigation may carry to the page it opens (SvelteKit's `page.state`).
declare global {
	namespace App {
		interface PageState {
			/** E03-REQ-200 — the study opened from the watchlist existed already. */
			existed?: boolean;
			/** E03-REQ-213 — the study of this symbol was just deleted: the Studies list says so. */
			deleted?: string;
		}
	}
}

export {};

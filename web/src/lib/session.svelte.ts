// Who is signed in, and the state of the installation.
import * as server from './commands';
import { useLanguage, type Language } from './text.svelte';

class Session {
	installation = $state<server.Installation | null>(null);
	refusal = $state<server.Refusal | null>(null);
	/** Why the sign-in page is there, when the member did not ask for it. */
	ended = $state<server.Refusal | null>(null);
	/** Someone has just signed in: the page gives them the focus. */
	arrived = $state(false);
	/** The language a visitor chose before signing in. */
	#chosen: Language | null = null;

	async read(): Promise<void> {
		this.refusal = null;
		try {
			const installation = await server.readInstallation();
			if (installation.member) useLanguage(installation.member.language);
			this.installation = installation;
		} catch (e) {
			this.refusal = asRefusal(e);
		}
	}

	/** After a sign-in or the creation of the first account. */
	async enter(member: server.Member): Promise<void> {
		if (!this.installation) return;
		this.ended = null;
		this.arrived = true;
		useLanguage(member.language);
		this.installation = { ...this.installation, needs_setup: false, member };
		// A choice made on the sign-in page is a choice of this member, for good.
		const chosen = this.#chosen;
		this.#chosen = null;
		if (chosen && chosen !== member.language) {
			await this.chooseLanguage(chosen).catch(asRefusal);
		}
	}

	async leave(): Promise<void> {
		await server.signOut();
		if (this.installation) this.installation = { ...this.installation, member: null };
	}

	/** A member's choice goes to their account first, and shows only once it is kept. */
	async chooseLanguage(language: Language): Promise<void> {
		const member = this.installation?.member;
		if (member) {
			try {
				await server.saveLanguage(language);
			} catch (e) {
				this.noticeEnded(e);
				throw e;
			}
			member.language = language;
		} else {
			this.#chosen = language;
		}
		useLanguage(language);
	}

	/** When the server no longer knows the session, the sign-in page takes over. */
	noticeEnded(e: unknown): void {
		const refusal = asRefusal(e);
		if (refusal.code === 'not_signed_in' && this.installation) {
			this.ended = refusal;
			this.installation = { ...this.installation, member: null };
		}
	}
}

export const session = new Session();

export function asRefusal(e: unknown): server.Refusal {
	if (e instanceof server.Refusal) return e;
	console.error(e);
	return new server.Refusal('internal');
}

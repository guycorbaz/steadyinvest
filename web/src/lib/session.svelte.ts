// Who is signed in, and the state of the installation.
import * as server from './commands';
import { useLanguage, useNumberFormat, type Language, type NumberFormat } from './text.svelte';

class Session {
	installation = $state<server.Installation | null>(null);
	refusal = $state<server.Refusal | null>(null);
	/** Why the sign-in page is there, when the member did not ask for it. */
	ended = $state<server.Refusal | null>(null);
	/** A failure to tell in the header of the page. */
	notice = $state<server.Refusal | null>(null);
	/** Someone has just signed in: the page gives them the focus. */
	arrived = $state(false);
	/** Asked before signing out, by a page that shows something it cannot show again. */
	mayLeave: (() => boolean) | null = null;
	/** The language a visitor chose before signing in. */
	#chosen: Language | null = null;

	async read(): Promise<void> {
		this.refusal = null;
		try {
			const installation = await server.readInstallation();
			if (installation.member) {
				useLanguage(installation.member.language);
				useNumberFormat(installation.member.number_format);
			}
			this.installation = installation;
		} catch (e) {
			this.refusal = asRefusal(e);
		}
	}

	/** After a sign-in or the creation of the first account. */
	async enter(member: server.Member): Promise<void> {
		if (!this.installation) return;
		this.ended = null;
		this.notice = null;
		this.arrived = true;
		useLanguage(member.language);
		useNumberFormat(member.number_format);
		this.installation = { ...this.installation, needs_setup: false, member };
		// A choice made on the sign-in page is a choice of this member, for good.
		const chosen = this.#chosen;
		this.#chosen = null;
		if (chosen && chosen !== member.language) {
			await this.chooseLanguage(chosen).catch((e) => (this.notice = asRefusal(e)));
		}
	}

	async signOut(): Promise<void> {
		if (this.mayLeave && !this.mayLeave()) return;
		this.notice = null;
		try {
			await server.signOut();
			if (this.installation) this.installation = { ...this.installation, member: null };
		} catch (e) {
			this.notice = asRefusal(e);
		}
	}

	/** The form that had the focus is gone: a screen reader goes on from the new page. */
	welcome = (main: HTMLElement): void => {
		if (!this.arrived) return;
		this.arrived = false;
		main.focus();
	};

	/** A member's choice goes to their account first, and shows only once it is kept. */
	async chooseLanguage(language: Language): Promise<void> {
		const member = this.installation?.member;
		if (member) {
			try {
				await server.saveLanguage(language);
			} catch (e) {
				// The sign-in page that follows speaks the language just chosen, and the choice holds.
				if (this.noticeEnded(e)) {
					this.#chosen = language;
					useLanguage(language);
					return;
				}
				throw e;
			}
			member.language = language;
		} else {
			this.#chosen = language;
		}
		useLanguage(language);
	}

	/** How this member reads numbers, kept with their account (E03-REQ-29). */
	async chooseNumberFormat(format: NumberFormat): Promise<void> {
		await server.saveNumberFormat(format);
		const member = this.installation?.member;
		if (member) member.number_format = format;
		useNumberFormat(format);
	}

	/** E03-REQ-147 — one axis or separate axes on the growth chart, kept with the account. */
	async chooseChartAxes(axes: server.ChartAxes): Promise<void> {
		await server.saveChartAxes(axes);
		const member = this.installation?.member;
		if (member) member.chart_axes = axes;
	}

	/** The temporary password is replaced: everything else opens. */
	passwordChosen(): void {
		if (this.installation?.member) this.installation.member.must_change_password = false;
		this.arrived = true;
	}

	/** Run one command. Gives the refusal to show, or nothing: a session that has ended shows the
	 * sign-in page instead. */
	async attempt(work: () => Promise<void>): Promise<server.Refusal | null> {
		try {
			await work();
			return null;
		} catch (e) {
			return this.noticeEnded(e) ? null : asRefusal(e);
		}
	}

	/** When the server no longer knows the session, the sign-in page takes over. */
	noticeEnded(e: unknown): boolean {
		const refusal = asRefusal(e);
		if (refusal.code === 'not_signed_in' && this.installation) {
			this.ended = refusal;
			this.installation = { ...this.installation, member: null };
			return true;
		}
		return false;
	}
}

export const session = new Session();

export function asRefusal(e: unknown): server.Refusal {
	if (e instanceof server.Refusal) return e;
	console.error(e);
	return new server.Refusal('internal');
}

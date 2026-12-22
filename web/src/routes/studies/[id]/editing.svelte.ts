// The editing session of a study page: the lock of this tab, the poll that follows it, and the
// queue of the changes it saves (E03-REQ-31 to 37, 52 to 66). The page holds the study and its
// fields; it gives this module what it needs of them as `Host`.
import * as server from '#lib/commands.ts';
import { asRefusal, session } from '#lib/session.svelte.ts';
import { t } from '#lib/text.svelte.ts';

/** How this tab's session ended (E03-REQ-58): its fields stay, read-only, until closed. */
export type Ended =
	| NonNullable<server.LockState['ended']>
	| { at: null; reason: 'unknown'; by: null };
export type Status =
	| { kind: 'saving' }
	| { kind: 'saved'; at: string }
	| { kind: 'failed'; refusal: server.Refusal; retry: (() => void) | null };
type Held = { token: string; session: string };

/** What the page does for its editing session. */
export type Host = {
	id: () => string;
	study: () => server.Study | null;
	/** Read the study again and show it. */
	read: () => Promise<void>;
	/** A change leaves: gives what to do with the study that comes back. */
	changing: () => (study: server.Study) => void;
	/** Say a refusal above the form. */
	refuse: (refusal: server.Refusal) => void;
	/** The lock is gone: no line moves any more. */
	dropPreview: () => void;
	/** Read the study again because its splits changed. */
	readSplits: () => Promise<void>;
	/** A line is held under the pointer. */
	dragging: () => boolean;
	/** The open judgment proposals of agents, as the last poll gave them (epic 7, story 5). */
	proposals: (ids: string[]) => void;
};

export class Editing {
	#host: Host;
	/** The token and the session of this tab's editing session, kept while the tab lives (AD-8). */
	token = $state<string | null>(null);
	#mySession = $state<string | null>(null);
	/** This tab holds the open session; another tab of the same member does not (E03-REQ-60). */
	editing = $derived.by(() => {
		const editor = this.#host.study()?.editor;
		return (
			this.token !== null &&
			editor?.you === true &&
			editor.session != null &&
			editor.session === this.#mySession
		);
	});
	ended = $state<Ended | null>(null);
	/** The fields of the entry are shown: editable while editing, read-only once the lock ended. */
	fieldsShown = $derived(this.editing || this.ended !== null);
	/** The end of the lock without more input, and the server's clock, from the last poll. */
	endsAt = $state<{ at: string; left: number; received: number } | null>(null);
	/** The clock of the countdown, ticking each second while an end is known. */
	#clock = $state(Date.now());
	/** A newer version than the one shown, and who saved it (E03-REQ-66). */
	newer = $state<string | null>(null);
	/** The session of this member ended on the server while fields are shown (E03-REQ-59). */
	signedOut = $state(false);
	/** The last poll did not reach the server (E03-REQ-59). */
	offline = $state(false);
	status = $state<Status | null>(null);
	/** The last input sent as a signal, or saved, in this tab (E03-REQ-54). */
	#lastSignal = 0;
	#polling = false;
	/** Changes whenever this tab takes or drops a lock: an answer to a poll sent before is stale. */
	#epoch = 0;
	/** The number of the last lock request sent, and of the last answer applied: an answer older
	 * than one already applied is dropped. */
	#sent = 0;
	#applied = 0;
	/** One change at a time, each on the version the one before left. */
	#queue: Promise<unknown> = Promise.resolve();

	/** Made while the page is: its effects end with the page. */
	constructor(host: Host) {
		this.#host = host;
		$effect(() => {
			if (!this.endsAt) return;
			this.#clock = Date.now();
			const timer = setInterval(() => (this.#clock = Date.now()), 1000);
			return () => clearInterval(timer);
		});
		/** E03-REQ-64, 65 — every 5 seconds while the page is visible, at once when it shows again,
		 * never while it is hidden. */
		$effect(() => {
			if (!host.id()) return;
			let timer: ReturnType<typeof setInterval> | null = null;
			const start = () => (timer ??= setInterval(() => void this.poll(), 5000));
			const stop = () => {
				if (timer) clearInterval(timer);
				timer = null;
			};
			const shown = () => {
				if (document.visibilityState === 'visible') {
					void this.poll();
					start();
				} else stop();
			};
			if (document.visibilityState === 'visible') start();
			document.addEventListener('visibilitychange', shown);
			return () => {
				stop();
				document.removeEventListener('visibilitychange', shown);
			};
		});
	}

	/** The page shows another study. */
	reset() {
		this.token = null;
		this.#mySession = null;
		this.ended = null;
		this.endsAt = null;
		this.newer = null;
		this.signedOut = false;
		this.offline = false;
		this.status = null;
	}

	/** The time left before the end, from the server's clock at the last poll. */
	countdown(end: { left: number; received: number }): string {
		const left = Math.max(0, Math.round((end.left - (this.#clock - end.received)) / 1000));
		return t('study-time-left', {
			minutes: String(Math.floor(left / 60)),
			seconds: String(left % 60).padStart(2, '0')
		});
	}

	#lockKey = () => `steadyinvest-lock-${this.#host.id()}`;

	#remembered(): Held | null {
		try {
			const kept = JSON.parse(sessionStorage.getItem(this.#lockKey()) ?? 'null');
			return typeof kept?.token === 'string' && typeof kept?.session === 'string' ? kept : null;
		} catch {
			return null;
		}
	}

	#remember(held: Held | null) {
		try {
			if (held) sessionStorage.setItem(this.#lockKey(), JSON.stringify(held));
			else sessionStorage.removeItem(this.#lockKey());
		} catch {
			// The browser keeps nothing: the lock lasts as long as this page.
		}
	}

	#hold(held: Held | null) {
		this.#epoch += 1;
		this.#remember(held);
		this.token = held?.token ?? null;
		this.#mySession = held?.session ?? null;
	}

	#endedUnknown() {
		this.ended = { at: null, reason: 'unknown', by: null };
		this.#hold(null);
	}

	/** Before the page shows a study it read: this tab's session may have ended since the last poll
	 * (an administrator, the idle time). The page learns when and why first, so that the fields stay
	 * with what was typed (E03-REQ-58). */
	async beforeShowing(fresh: server.Study) {
		if (this.token !== null && !(fresh.editor?.you && fresh.editor.session === this.#mySession)) {
			await this.poll(true);
			if (this.token !== null) this.#endedUnknown();
		}
	}

	/** Once it is shown. A reload keeps editing when this tab's session is still the open one. */
	afterShowing(fresh: server.Study) {
		this.newer = null;
		if (this.token === null) {
			const kept = this.#remembered();
			if (kept && fresh.editor?.you && fresh.editor.session === kept.session) this.#hold(kept);
			else this.#remember(null);
		}
	}

	/** Run one command. A session that ended hands the page to the sign-in page, unless fields of
	 * an entry are shown: they are never lost that way (E03-REQ-59). */
	async attempt(work: () => Promise<void>): Promise<server.Refusal | null> {
		try {
			await work();
			return null;
		} catch (e) {
			const refused = asRefusal(e);
			if (refused.code !== 'not_signed_in') return refused;
			if (this.fieldsShown) this.signedOut = true;
			else session.noticeEnded(refused);
			return null;
		}
	}

	/** Ask for the lock and the version. Never input (E03-REQ-55). `now` asks even while the
	 * regular poll is under way, whose answer may predate what the page just learned. */
	async poll(now = false) {
		if (!this.#host.study() || (this.#polling && !now)) return;
		this.#polling = true;
		const asked = { id: this.#host.id(), epoch: this.#epoch, number: ++this.#sent };
		try {
			const state = await server.readLock(asked.id, this.#mySession);
			// An answer for another study, from before this tab took or dropped a lock, or older
			// than one already applied, is stale.
			if (
				asked.id !== this.#host.id() ||
				asked.epoch !== this.#epoch ||
				asked.number < this.#applied
			)
				return;
			this.#applied = asked.number;
			this.#apply(state);
			this.offline = false;
			this.signedOut = false;
		} catch (e) {
			if (asked.id !== this.#host.id()) return;
			const refused = asRefusal(e);
			if (refused.code === 'not_signed_in') {
				// Open fields are never lost to the sign-in page: the member chooses (E03-REQ-59).
				if (this.fieldsShown) this.signedOut = true;
				else session.noticeEnded(refused);
			} else this.offline = true;
		} finally {
			this.#polling = false;
		}
	}

	#apply(state: server.LockState) {
		const study = this.#host.study();
		if (!study) return;
		const open = state.editor;
		// This tab's session is no longer the open one: say when and why (E03-REQ-58, 60, 63).
		if (this.token !== null && (!open?.you || open.session !== this.#mySession)) {
			// No reason is invented when the server gave none (checklist §1).
			this.ended = state.ended ?? { at: null, reason: 'unknown', by: null };
			this.#hold(null);
			this.status = null;
			this.#host.dropPreview();
		}
		study.editor = open
			? { name: open.name, since: open.since, you: open.you, session: open.session }
			: null;
		this.endsAt =
			open?.you && open.ends_at && open.session === this.#mySession
				? {
						at: open.ends_at,
						left: Date.parse(open.ends_at) - Date.parse(state.now),
						received: Date.now()
					}
				: null;
		// The values shown stay; a band offers the newer version (E03-REQ-66).
		this.newer = !this.editing && state.version > study.version ? state.saved_by : null;
		this.#followSplits(study, state);
		// An agent proposes, or a member decides elsewhere, without a new version of the study.
		this.#host.proposals(state.proposals ?? []);
	}

	/** A split that starts or stops waiting makes no version of the study. On the version shown, the
	 * study is read again after the changes under way, with the verdict as it now is; what is typed
	 * stays in its field. While the page offers a newer version, no value moves: the splits alone
	 * are shown, and that version brings its verdict. */
	#followSplits(study: server.Study, state: server.LockState) {
		if (JSON.stringify(study.open_splits) === JSON.stringify(state.open_splits)) return;
		if (state.version !== study.version) {
			if (this.newer) study.open_splits = state.open_splits;
			return;
		}
		this.#readSplits();
	}

	/** A read that a split change put off while a line was held. */
	#splitsLate = false;

	/** Read the study for its splits, after the changes under way. While a line is held, its values
	 * would jump under the pointer: the read waits for the release ({@link released}). */
	#readSplits() {
		const id = this.#host.id();
		const read = async () => {
			if (id !== this.#host.id()) return;
			if (this.#host.dragging()) {
				this.#splitsLate = true;
				return;
			}
			this.#splitsLate = false;
			await this.attempt(this.#host.readSplits);
		};
		this.#queue = this.#queue.then(read, read);
	}

	/** The held line is released, or dropped: the read put off for a split is done now, after the
	 * entry of the release. */
	released() {
		if (this.#splitsLate) this.#readSplits();
	}

	/** E03-REQ-54 — input in this tab, at most once every 30 seconds unless the member asks. */
	async signal(force = false) {
		const held = this.token;
		if (!held) return;
		const now = Date.now();
		if (!force && now - this.#lastSignal < 30_000) return;
		this.#lastSignal = now;
		try {
			await server.signalActivity(this.#host.id(), held);
		} catch (e) {
			// A lost lock shows at the next poll; asking now says it at once.
			if (asRefusal(e).code === 'no_lock') void this.poll(true);
		}
	}

	/** E03-REQ-56 — "Keep editing" is input, sent at once. */
	async keep() {
		await this.signal(true);
		await this.poll(true);
	}

	/** E03-REQ-31 — "Edit" takes the lock for this member. */
	start(): Promise<server.Refusal | null> {
		return this.attempt(async () => {
			const lock = await server.takeLock(this.#host.id());
			this.#hold({ token: lock.token, session: lock.session });
			this.status = null;
			this.#lastSignal = Date.now();
			await this.#host.read();
			// The fields of an ended lock become editable again, with what was typed in them: they
			// stay shown until the page knows that it edits.
			this.ended = null;
		});
	}

	/** "Finish editing", after the changes under way; `closed` once the lock is given back. */
	async finish(held: string, closed: () => void): Promise<server.Refusal | null> {
		await this.#queue;
		const failed = await this.attempt(() => server.endLock(this.#host.id(), held));
		if (failed && failed.code !== 'no_lock') return failed;
		this.#hold(null);
		this.endsAt = null;
		this.status = null;
		closed();
		return this.attempt(this.#host.read);
	}

	/** E03-REQ-35, 37 — a change sent with the lock and the version; the study comes back
	 * calculated again (E03-REQ-49). The status line says what became of it. */
	send(
		work: (held: string, version: number) => Promise<server.Study>,
		retry: () => void
	): Promise<boolean> {
		const run = async (): Promise<boolean> => {
			const held = this.token;
			const study = this.#host.study();
			if (!held || !study) return false;
			this.status = { kind: 'saving' };
			let refused: server.Refusal;
			try {
				const changed = this.#host.changing();
				changed(await work(held, study.version));
				this.status = { kind: 'saved', at: new Date().toISOString() };
				this.signedOut = false;
				this.offline = false;
				// A confirmed entry is input on the server (E03-REQ-55).
				this.#lastSignal = Date.now();
				return true;
			} catch (e) {
				refused = asRefusal(e);
			}
			// The session ended: the field keeps its value, never handed to the sign-in page
			// (E03-REQ-59); once signed in again elsewhere, Retry saves it.
			if (refused.code === 'not_signed_in') this.signedOut = true;
			// Nothing to undo is not a failed save: the page says it once, above the form.
			if (refused.code === 'nothing_to_undo') {
				this.status = null;
				this.#host.refuse(refused);
				return false;
			}
			// Retry helps only when the server was not reached; a refusal says what to do instead.
			const lost = ['server_unreachable', 'database_unreachable', 'internal', 'not_signed_in'];
			this.status = {
				kind: 'failed',
				refusal: refused,
				retry: lost.includes(refused.code) ? retry : null
			};
			if (refused.code === 'no_lock') {
				// The lock is gone: the page says it once above the form, then when and why, keeps
				// the fields read-only, and offers "Edit again" (E03-REQ-58).
				this.status = null;
				this.#host.refuse(refused);
				await this.poll(true);
				if (this.token !== null) this.#endedUnknown();
			} else if (refused.code === 'stale_version' || refused.code === 'validation_blocked') {
				// Another version is saved, or something blocks the validation since the page read
				// the study: the page shows it as it is; the fields keep what was typed.
				await this.attempt(this.#host.read);
			}
			return false;
		};
		const next = this.#queue.then(run, run);
		this.#queue = next;
		return next;
	}
}

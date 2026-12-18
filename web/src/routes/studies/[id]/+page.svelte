<!-- E03-REQ-21 to 30 — a study opens for reading, as the SSG form: the header, then sections 1 to 5,
     each foldable with a summary line. Every figure comes from the server (AD-10): this page only
     changes the separators of the numbers.
     E03-REQ-31 to 51, 67 — "Edit" takes the lock; each confirmed entry is saved at once and the
     server sends the study back, calculated again.
     E03-REQ-52 to 66 — a visible page asks for the lock and the version every 5 seconds: the others
     see who edits, the holder sees the end coming, a lock that ended says when and why, and a
     reader is told of a newer version without values changing under their eyes.
     E03-REQ-83 to 90 — the charts of sections 1 and 3: the lock holder drags a judgment line or
     moves it with the arrow keys; the server previews each move, one request at a time, and the
     value is stored once, by an ordinary entry, when the line is released.
     E03-REQ-91 to 105 — in edit mode, the panel lists what blocks the validation, each item leading
     to its place, and "Validate" waits until it is empty; the state, the band and the comparison
     with the validation are for every reader.
     E03-REQ-106 to 116 — notes without the lock, the open concerns beside the verdict, the history
     with an earlier revision; on a narrow screen only the verdict bar, the judgments and the notes
     with "Add a note" (no grid entry, no line dragging). -->
<script lang="ts">
	import { page } from '$app/state';
	import { tick } from 'svelte';
	import * as server from '#lib/commands.ts';
	import { editable, typedNumber } from '#lib/decimal.ts';
	import Entry from '#lib/Entry.svelte';
	import { asRefusal, session } from '#lib/session.svelte.ts';
	import { amount, numberFormat, shortDay, shortMoment, shortTime, t } from '#lib/text.svelte.ts';
	import {
		blockerItems,
		CRITERIA,
		criterionName,
		criterionText,
		gapText,
		proposalText,
		proposedSource,
		ratioText,
		verdictSummary,
		warningTexts
	} from '#lib/verdict.ts';
	import Comparison from './Comparison.svelte';
	import GrowthChart from './GrowthChart.svelte';
	import History from './History.svelte';
	import Notes from './Notes.svelte';
	import PeChart from './PeChart.svelte';
	import VerdictBar from './VerdictBar.svelte';

	type Kind = server.YearlyKind;
	const id = $derived(page.params.id ?? '');

	let study = $state<server.Study | null>(null);
	let refusal = $state<server.Refusal | null>(null);
	let done = $state<string | null>(null);
	let refreshing = $state(false);
	let folded = $state<number[]>([]);
	let opened = $state<{ year: number; kind: Kind } | null>(null);
	const changes = $derived(session.installation?.member?.access_level !== 'read_only');
	const administrator = $derived(session.installation?.member?.access_level === 'administrator');
	/** A preview of the study while a line moves (E03-REQ-87): shown, never stored. */
	let preview = $state<server.Study | null>(null);
	/** The line that moves, and the value it shows, not stored yet (E03-REQ-85). */
	let moving = $state<{ field: server.LineJudgment; value: string } | null>(null);
	/** The study as shown: the preview of a moving line, or the study as stored. */
	const shown = $derived(preview ?? study);
	const f = $derived(shown?.figures ?? null);

	/** The token and the session of this tab's editing session, kept while the tab lives (AD-8). */
	let token = $state<string | null>(null);
	let mySession = $state<string | null>(null);
	/** This tab holds the open session; another tab of the same member does not (E03-REQ-60). */
	const editing = $derived(
		token !== null &&
			study?.editor?.you === true &&
			study.editor.session != null &&
			study.editor.session === mySession
	);
	/** How this tab's session ended (E03-REQ-58): its fields stay, read-only, until closed. */
	type Ended =
		| NonNullable<server.LockState['ended']>
		| { at: null; reason: 'unknown'; by: null };
	let ended = $state<Ended | null>(null);
	/** The fields of the entry are shown: editable while editing, read-only once the lock ended. */
	const fieldsShown = $derived(editing || ended !== null);
	/** The end of the lock without more input, and the server's clock, from the last poll. */
	let endsAt = $state<{ at: string; left: number; received: number } | null>(null);
	/** The clock of the countdown, ticking each second while an end is known. */
	let clock = $state(Date.now());
	$effect(() => {
		if (!endsAt) return;
		clock = Date.now();
		const timer = setInterval(() => (clock = Date.now()), 1000);
		return () => clearInterval(timer);
	});
	/** The time left before the end, from the server's clock at the last poll. */
	function countdown(end: { left: number; received: number }): string {
		const left = Math.max(0, Math.round((end.left - (clock - end.received)) / 1000));
		return t('study-time-left', {
			minutes: String(Math.floor(left / 60)),
			seconds: String(left % 60).padStart(2, '0')
		});
	}
	/** A newer version than the one shown, and who saved it (E03-REQ-66). */
	let newer = $state<string | null>(null);
	/** The session of this member ended on the server while fields are shown (E03-REQ-59). */
	let signedOut = $state(false);
	/** The last poll did not reach the server (E03-REQ-59). */
	let offline = $state(false);
	/** The last input sent as a signal, or saved, in this tab (E03-REQ-54). */
	let lastSignal = 0;
	let polling = false;
	/** Changes whenever this tab takes or drops a lock: an answer to a poll sent before is stale. */
	let epoch = 0;
	/** The number of the last lock request sent, and of the last answer applied: an answer older
	 * than one already applied is dropped. */
	let sent = 0;
	let applied = 0;
	type Status =
		| { kind: 'saving' }
		| { kind: 'saved'; at: string }
		| { kind: 'failed'; refusal: server.Refusal; retry: (() => void) | null };
	let status = $state<Status | null>(null);
	/** One change at a time, each on the version the one before left. */
	let queue: Promise<unknown> = Promise.resolve();
	/** The cell being typed in, opened by a key. */
	let typing = $state<{ year: number; kind: Kind; initial?: string } | null>(null);
	let extraYears = $state<number[]>([]);
	let newYear = $state('');
	let details = $state<{ field: server.JudgmentField; read: server.JudgmentDetails } | null>(null);
	let allChecked = $state(false);
	/** The verdict said to screen readers, politely, once a recalculation ends (screens, section 6). */
	let announced = $state('');
	const decimal = $derived(numberFormat() === 'space' ? ',' : '.');
	const openedCell = $derived(
		opened && study
			? (study.years.find((y) => y.year === opened!.year)?.cells[opened.kind] ?? null)
			: null
	);
	/** The years of the form, with those added for typing. */
	const rows = $derived.by(() => {
		const years = [...(study?.years ?? [])];
		for (const year of extraYears) {
			if (!years.some((y) => y.year === year)) {
				const cells = Object.fromEntries(server.YEARLY_KINDS.map((k) => [k, null]));
				years.push({ year, cells: cells as server.StudyYear['cells'] });
			}
		}
		return years.sort((a, b) => a.year - b.year);
	});

	const lockKey = () => `steadyinvest-lock-${id}`;
	type Held = { token: string; session: string };
	function remembered(): Held | null {
		try {
			const kept = JSON.parse(sessionStorage.getItem(lockKey()) ?? 'null');
			return typeof kept?.token === 'string' && typeof kept?.session === 'string' ? kept : null;
		} catch {
			return null;
		}
	}
	function remember(held: Held | null) {
		try {
			if (held) sessionStorage.setItem(lockKey(), JSON.stringify(held));
			else sessionStorage.removeItem(lockKey());
		} catch {
			// The browser keeps nothing: the lock lasts as long as this page.
		}
	}
	function hold(held: Held | null) {
		epoch += 1;
		remember(held);
		token = held?.token ?? null;
		mySession = held?.session ?? null;
	}

	const none = () => t('study-none');
	/** A figure from the server in the member's number format, or "—". */
	const n = (value: string | null | undefined) => (value == null ? none() : amount(value));
	const pct = (value: string | null | undefined) => (value == null ? none() : `${amount(value)} %`);

	async function read() {
		const fresh = await server.readStudy(id);
		// This tab's session ended since the last poll (an administrator, the idle time): the page
		// learns when and why first, so that the fields stay with what was typed (E03-REQ-58).
		if (token !== null && !(fresh.editor?.you && fresh.editor.session === mySession)) {
			await poll(true);
			if (token !== null) {
				ended = { at: null, reason: 'unknown', by: null };
				hold(null);
			}
		}
		study = fresh;
		// The preview is of the version before; a moved value not saved yet stays shown, like a
		// typed one (E03-REQ-37).
		dropPreview(true);
		folded = study.folded;
		newer = null;
		// A reload keeps editing when this tab's session is still the open one.
		if (token === null) {
			const kept = remembered();
			if (kept && study.editor?.you && study.editor.session === kept.session) hold(kept);
			else remember(null);
		}
	}

	$effect(() => {
		if (!id) return;
		opened = null;
		done = null;
		token = null;
		mySession = null;
		ended = null;
		endsAt = null;
		newer = null;
		signedOut = false;
		offline = false;
		status = null;
		typing = null;
		details = null;
		extraYears = [];
		announced = '';
		dropPreview();
		attempt(read).then((r) => (refusal = r));
	});

	/** E03-REQ-64, 65 — every 5 seconds while the page is visible, at once when it shows again,
	 * never while it is hidden. */
	$effect(() => {
		if (!id) return;
		let timer: ReturnType<typeof setInterval> | null = null;
		const start = () => (timer ??= setInterval(() => void poll(), 5000));
		const stop = () => {
			if (timer) clearInterval(timer);
			timer = null;
		};
		const shown = () => {
			if (document.visibilityState === 'visible') {
				void poll();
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

	/** Run one command. A session that ended hands the page to the sign-in page, unless fields of
	 * an entry are shown: they are never lost that way (E03-REQ-59). */
	async function attempt(work: () => Promise<void>): Promise<server.Refusal | null> {
		try {
			await work();
			return null;
		} catch (e) {
			const refused = asRefusal(e);
			if (refused.code !== 'not_signed_in') return refused;
			if (fieldsShown) signedOut = true;
			else session.noticeEnded(refused);
			return null;
		}
	}

	/** Ask for the lock and the version. Never input (E03-REQ-55). `now` asks even while the
	 * regular poll is under way, whose answer may predate what the page just learned. */
	async function poll(now = false) {
		if (!study || (polling && !now)) return;
		polling = true;
		const asked = { id, epoch, number: ++sent };
		try {
			const state = await server.readLock(id, mySession);
			// An answer for another study, from before this tab took or dropped a lock, or older
			// than one already applied, is stale.
			if (asked.id !== id || asked.epoch !== epoch || asked.number < applied) return;
			applied = asked.number;
			applyLock(state);
			offline = false;
			signedOut = false;
		} catch (e) {
			if (asked.id !== id) return;
			const refused = asRefusal(e);
			if (refused.code === 'not_signed_in') {
				// Open fields are never lost to the sign-in page: the member chooses (E03-REQ-59).
				if (fieldsShown) signedOut = true;
				else session.noticeEnded(refused);
			} else offline = true;
		} finally {
			polling = false;
		}
	}

	function applyLock(state: server.LockState) {
		if (!study) return;
		const open = state.editor;
		// This tab's session is no longer the open one: say when and why (E03-REQ-58, 60, 63).
		if (token !== null && (!open?.you || open.session !== mySession)) {
			// No reason is invented when the server gave none (checklist §1).
			ended = state.ended ?? { at: null, reason: 'unknown', by: null };
			hold(null);
			status = null;
			dropPreview();
		}
		study.editor = open
			? { name: open.name, since: open.since, you: open.you, session: open.session }
			: null;
		endsAt =
			open?.you && open.ends_at && open.session === mySession
				? {
						at: open.ends_at,
						left: Date.parse(open.ends_at) - Date.parse(state.now),
						received: Date.now()
					}
				: null;
		// The values shown stay; a band offers the newer version (E03-REQ-66).
		newer = !editing && state.version > study.version ? state.saved_by : null;
	}

	/** E03-REQ-54 — input in this tab, at most once every 30 seconds unless the member asks. */
	async function signal(force = false) {
		const held = token;
		if (!held) return;
		const now = Date.now();
		if (!force && now - lastSignal < 30_000) return;
		lastSignal = now;
		try {
			await server.signalActivity(id, held);
		} catch (e) {
			// A lost lock shows at the next poll; asking now says it at once.
			if (asRefusal(e).code === 'no_lock') void poll(true);
		}
	}

	/** E03-REQ-56 — "Keep editing" is input, sent at once. */
	async function keepEditing() {
		await signal(true);
		await poll(true);
	}

	/** E03-REQ-66 — the reader asks for the newer version; the focus stays where it is. */
	async function showNewer() {
		refusal = await attempt(read);
	}

	/** E03-REQ-61, 62 — an administrator ends the session they see, after confirming it with the
	 * holder's last input. */
	async function endTheirEditing() {
		const holder = study?.editor;
		if (!holder) return;
		const state = await server.readLock(id, null).catch((e) => {
			refusal = asRefusal(e);
			return null;
		});
		const open = state?.editor;
		if (!open?.session || !open.last_input) return;
		asking = {
			name: open.name,
			session: open.session,
			question: t('study-end-question', { name: open.name, time: when(open.last_input) })
		};
	}

	/** The administrator's question before ending another member's editing, in the page. */
	let asking = $state<{ name: string; session: string; question: string } | null>(null);
	let askingDialog = $state<HTMLDialogElement | null>(null);
	$effect(() => {
		if (asking && askingDialog && !askingDialog.open) askingDialog.showModal();
	});

	async function endConfirmed() {
		const asked = asking;
		askingDialog?.close();
		if (!asked) return;
		refusal = await attempt(async () => {
			await server.endLockOf(id, asked.session);
			done = t('study-ended-by-you', { name: asked.name });
		});
		await poll(true);
	}

	/** A time of today as `14:05`, of another day with its date. */
	function when(at: string): string {
		return new Date(at).toDateString() === new Date().toDateString()
			? shortTime(at)
			: shortMoment(at);
	}

	function endedText(end: Ended): string {
		if (end.at === null) return t('study-ended-unknown');
		const time = when(end.at);
		if (end.reason === 'idle') return t('study-ended-idle', { time });
		if (end.reason === 'administrator') return t('study-ended-administrator', { name: end.by ?? '', time });
		if (end.reason === 'replaced') return t('study-ended-replaced', { time });
		return t('study-ended-finished', { time });
	}

	/** The fields of an ended lock are put away. */
	function closeEnded() {
		ended = null;
		typing = null;
	}

	/** E03-REQ-31 — "Edit" takes the lock for this member. */
	async function startEditing() {
		done = null;
		refusal = await attempt(async () => {
			const lock = await server.takeLock(id);
			hold({ token: lock.token, session: lock.session });
			status = null;
			lastSignal = Date.now();
			await read();
			// The fields of an ended lock become editable again, with what was typed in them: they
			// stay shown until the page knows that it edits.
			ended = null;
		});
	}

	async function finishEditing() {
		const held = token;
		if (!held) return;
		await queue;
		const failed = await attempt(() => server.endLock(id, held));
		if (failed && failed.code !== 'no_lock') {
			refusal = failed;
			return;
		}
		hold(null);
		endsAt = null;
		status = null;
		typing = null;
		refusal = await attempt(read);
	}

	/** E03-REQ-35, 37 — a change sent with the lock and the version; the study comes back
	 * calculated again (E03-REQ-49). The status line says what became of it. */
	function send(
		work: (held: string, version: number) => Promise<server.Study>,
		retry: () => void
	): Promise<boolean> {
		const run = async (): Promise<boolean> => {
			const held = token;
			if (!held || !study) return false;
			const version = study.version;
			status = { kind: 'saving' };
			allChecked = false;
			let refused: server.Refusal;
			try {
				const before = study ? verdictSummary(study) : '';
				study = await work(held, version);
				announce(before);
				status = { kind: 'saved', at: new Date().toISOString() };
				signedOut = false;
				offline = false;
				// A confirmed entry is input on the server (E03-REQ-55).
				lastSignal = Date.now();
				return true;
			} catch (e) {
				refused = asRefusal(e);
			}
			// The session ended: the field keeps its value, never handed to the sign-in page
			// (E03-REQ-59); once signed in again elsewhere, Retry saves it.
			if (refused.code === 'not_signed_in') signedOut = true;
			// Nothing to undo is not a failed save: the page says it once, above the form.
			if (refused.code === 'nothing_to_undo') {
				status = null;
				refusal = refused;
				return false;
			}
			// Retry helps only when the server was not reached; a refusal says what to do instead.
			const lost = ['server_unreachable', 'database_unreachable', 'internal', 'not_signed_in'];
			status = {
				kind: 'failed',
				refusal: refused,
				retry: lost.includes(refused.code) ? retry : null
			};
			if (refused.code === 'no_lock') {
				// The lock is gone: the page says it once above the form, then when and why, keeps
				// the fields read-only, and offers "Edit again" (E03-REQ-58).
				status = null;
				refusal = refused;
				await poll(true);
				if (token !== null) {
					ended = { at: null, reason: 'unknown', by: null };
					hold(null);
				}
			} else if (refused.code === 'stale_version' || refused.code === 'validation_blocked') {
				// Another version is saved, or something blocks the validation since the page read
				// the study: the page shows it as it is; the fields keep what was typed.
				await attempt(read);
			}
			return false;
		};
		const next = queue.then(run, run);
		queue = next;
		return next;
	}

	/** Say the verdict once when a recalculation changed it: after a saved entry here, after the
	 * end of a drag in the chart of story 3.6, never during one. */
	function announce(before: string) {
		if (!study) return;
		const now = verdictSummary(study);
		if (now !== before) announced = now;
	}

	/** The preview in flight, the move that waits for it, and a count that a stored entry raises:
	 * an answer to a preview sent before it is dropped. */
	let flight: Promise<void> | null = null;
	let nextMove: { field: server.LineJudgment; value: string } | null = null;
	let generation = 0;

	function dropPreview(keepMoved = false) {
		generation += 1;
		nextMove = null;
		if (!keepMoved) moving = null;
		preview = null;
	}

	/** The value a line and its fields show: where it is moved to, else as stored. */
	function lineValue(field: server.DecimalJudgment): string | null {
		return moving?.field === field ? moving.value : (study?.judgment.values[field] ?? null);
	}

	/** E03-REQ-85, 87 — a line moves: the line and its fields show the value at once; the server
	 * previews it, one request at a time, the last value last. A drag is input (E03-REQ-54). */
	function moveLine(field: server.LineJudgment, value: string) {
		if (!editing) return;
		moving = { field, value };
		void signal();
		nextMove = { field, value };
		if (!flight) flight = previewMoves().finally(() => (flight = null));
	}

	async function previewMoves() {
		while (nextMove) {
			const asked = nextMove;
			nextMove = null;
			const held = token;
			const at = study;
			if (!held || !at) return;
			const sent = generation;
			try {
				const seen = await server.preview(id, held, at.version, asked.field, asked.value);
				if (sent === generation && moving) preview = seen;
			} catch (e) {
				// A lost lock shows at once; any other refusal waits for the release, whose entry
				// says what became of it.
				const code = asRefusal(e).code;
				if (code === 'no_lock' || code === 'not_signed_in') void poll(true);
			}
		}
	}

	/** E03-REQ-86, 90 — the line is released: its value is stored by an ordinary entry, after the
	 * preview in flight, and the verdict is said once. */
	async function settleLine(field: server.LineJudgment, value: string) {
		nextMove = null;
		if (flight) await flight;
		generation += 1;
		// Not saved: the line and its fields keep the value, and Retry saves it (E03-REQ-37).
		await save({ kind: 'judgment', field, value });
		// Another line moved meanwhile keeps its own preview.
		if (!moving || moving.field === field) preview = null;
	}

	/** E03-REQ-72 — the proposal becomes this member's judgment; the server calculates it. */
	function acceptProposal(field: 'projected_sales_growth_pct' | 'projected_eps_growth_pct') {
		void save({ kind: 'accept', field });
	}

	async function save(entry: server.Entry): Promise<boolean> {
		const saved = await send(
			(held, version) => server.enter(id, held, version, entry),
			() => void save(entry)
		);
		// A judgment of the moved line is stored (its release, Retry, or a value typed in its
		// field): the line shows the study again.
		if (saved && entry.kind === 'judgment' && moving?.field === entry.field) moving = null;
		return saved;
	}

	/** E03-REQ-98 — the server validates only when nothing blocks it, with the lock. */
	function validateStudy() {
		void send(
			(held, version) => server.validate(id, held, version),
			() => validateStudy()
		);
	}

	/** The height of the sticky block, so that a place brought into view clears it (app.css). */
	let stickyHeight = $state(0);
	$effect(() => {
		document.documentElement.style.setProperty('--sticky-height', `${stickyHeight}px`);
		return () => document.documentElement.style.removeProperty('--sticky-height');
	});

	/** E03-REQ-109 — the concerns not withdrawn, beside the verdict. */
	const concerns = $derived(study?.notes.filter((n) => n.concern && n.withdrawal === null) ?? []);

	/** E03-REQ-115 — an earlier value in its field, as if typed: the holder confirms it or presses
	 * Escape (INV-1: the copy saves nothing). */
	function copyValue(field: server.DecimalJudgment | 'rationale', text: string) {
		const box = document.getElementById(`j-${field}`);
		if (!(box instanceof HTMLInputElement || box instanceof HTMLTextAreaElement)) return;
		box.value = text;
		box.dispatchEvent(new Event('input', { bubbles: true }));
		box.focus();
	}

	/** E03-REQ-91 — the panel's items, each leading to its place. */
	const blockers = $derived(
		study ? blockerItems(study.blockers, (field) => judgmentName(field as server.JudgmentField)) : []
	);

	/** An item of the panel leads to its place: the figure, the judgment, the rationale, the
	 * price, or the year to add. */
	async function goTo(place: server.Blocker) {
		if ('figure' in place) {
			if (folded.includes(1)) folded = folded.filter((s) => s !== 1);
			await focusCell(place.year, place.figure);
			return;
		}
		let target: string;
		switch (place.kind) {
			case 'proposed':
				// The proposal is accepted or replaced beside the judgment that gives it: the item
				// names that judgment (UX review 2026-12-18, item 1).
				target = `j-${proposedSource(place.field)}`;
				break;
			case 'empty_judgment':
				target = `j-${place.field}`;
				break;
			case 'rationale':
				target = 'j-rationale';
				break;
			case 'stale_price':
			case 'missing_price':
				target = 'typed-price';
				break;
			default:
				if (folded.includes(1)) folded = folded.filter((s) => s !== 1);
				target = 'add-year';
		}
		await tick();
		reveal(document.getElementById(target));
	}

	/** Focus a place and bring it into view below the sticky verdict bar: `scroll-margin-top`
	 * (app.css) keeps it clear of the bar (UX review, item 11). */
	function reveal(element: HTMLElement | null) {
		if (!element) return;
		element.focus({ preventScroll: true });
		element.scrollIntoView({ block: 'nearest' });
	}

	function undoLast() {
		void send(
			(held, version) => server.undo(id, held, version),
			() => undoLast()
		);
	}

	/** E03-REQ-38 — a point or a comma; `undefined` when the text is not a number. */
	function number(text: string): string | null | undefined {
		const value = typedNumber(text, numberFormat() === 'comma');
		if (value === null) {
			status = { kind: 'failed', refusal: new server.Refusal('invalid_number'), retry: null };
			return undefined;
		}
		return value === '' ? null : value;
	}

	async function confirmFigure(year: number, kind: Kind, text: string, how: 'enter' | 'leave') {
		const value = number(text);
		if (value === undefined) return false;
		const saved = await save({ kind: 'figure', figure: kind, year, value });
		if (saved) closeTyping(how);
		return saved;
	}

	function closeTyping(how: 'enter' | 'leave' | 'escape') {
		const was = typing;
		typing = null;
		if (was && how !== 'leave') focusCell(was.year, was.kind);
	}

	async function focusCell(year: number, kind: Kind) {
		await tick();
		reveal(document.getElementById(`cell-${year}-${kind}`));
	}

	async function confirmJudgment(field: server.DecimalJudgment, text: string) {
		const value = number(text);
		if (value === undefined) return false;
		return save({ kind: 'judgment', field, value });
	}

	async function confirmPrice(text: string) {
		const value = number(text);
		if (value === undefined) return false;
		if (value === null) return true;
		return save({ kind: 'price', value });
	}

	/** A ✓ cell is protected: it is typed only once its ✓ is cleared, and the page says so. */
	function startTyping(year: number, kind: Kind, cell: server.FactCell | null, initial?: string) {
		if (cell?.tag === 'validated') {
			status = { kind: 'failed', refusal: new server.Refusal('checked_cell'), retry: null };
			return;
		}
		typing = { year, kind, initial };
	}

	/** E03-REQ-44 — the option is saved when chosen with the mouse, Space or Return, or when
	 * the focus leaves the group; arrow keys alone only move through the choices. */
	let arrowed = false;
	async function confirmOption(letter: 'a' | 'b' | 'c' | 'd') {
		if (!study || study.judgment.option === letter) return;
		const saved = await save({ kind: 'option', letter });
		if (!saved) {
			await tick();
			// A choice that was not saved is not shown as chosen.
			document
				.querySelectorAll<HTMLInputElement>('input[name="forecast-low-option"]')
				.forEach((r) => (r.checked = r.value === study?.judgment.option));
		}
	}

	function optionChange(e: Event) {
		const radio = e.currentTarget as HTMLInputElement;
		if (arrowed) arrowed = false;
		else void confirmOption(radio.value as 'a' | 'b' | 'c' | 'd');
	}

	function optionKey(e: KeyboardEvent) {
		const radio = e.currentTarget as HTMLInputElement;
		if (e.key.startsWith('Arrow')) arrowed = true;
		else if (e.key === 'Enter' && radio.checked) {
			e.preventDefault();
			void confirmOption(radio.value as 'a' | 'b' | 'c' | 'd');
		}
	}

	function optionLeave(e: FocusEvent) {
		const group = e.currentTarget as HTMLElement;
		if (group.contains(e.relatedTarget as Node | null)) return;
		arrowed = false;
		const chosen = group.querySelector<HTMLInputElement>('input:checked');
		if (chosen) void confirmOption(chosen.value as 'a' | 'b' | 'c' | 'd');
	}

	/** E03-REQ-41, 43 — Space sets ✓ on one cell; on a ✓ cell it sets "to review". */
	function check(year: number, kind: Kind, cell: server.FactCell) {
		void save({ kind: 'check', figure: kind, year, checked: cell.tag !== 'validated' });
	}

	/** E03-REQ-40 — the next cell after the focused one that is untagged or to review. */
	async function nextUnchecked() {
		if (folded.includes(1)) {
			folded = folded.filter((s) => s !== 1);
			await tick();
		}
		const order = rows.flatMap((y) =>
			server.YEARLY_KINDS.map((kind) => ({ year: y.year, kind, cell: y.cells[kind] }))
		);
		const here = order.findIndex(
			(c) => document.activeElement?.id === `cell-${c.year}-${c.kind}`
		);
		const open = (c: (typeof order)[number]) => c.cell !== null && c.cell.tag !== 'validated';
		const next = order.find((c, i) => i > here && open(c)) ?? order.find(open);
		allChecked = !next && order.some((c) => c.cell !== null);
		if (next) focusCell(next.year, next.kind);
	}

	function cellKey(e: KeyboardEvent, year: number, kind: Kind, cell: server.FactCell | null) {
		if (!editing || e.ctrlKey || e.metaKey || e.altKey) return;
		if (e.key === ' ') {
			e.preventDefault();
			if (cell) check(year, kind, cell);
		} else if (e.key === 'Enter' || e.key === 'F2') {
			e.preventDefault();
			startTyping(year, kind, cell);
		} else if (/^[0-9.,-]$/.test(e.key)) {
			e.preventDefault();
			startTyping(year, kind, cell, e.key);
		}
	}

	/** E03-REQ-54 — whatever changes a field (a key, a paste, a cut) is input; the chart of story
	 * 3.6 calls `signal()` when a line is dragged. */
	function pageInput(e: Event) {
		const target = e.target as HTMLElement | null;
		if (editing && target?.closest('input, textarea')) void signal();
	}

	/** N, anywhere but in a field. */
	function pageKey(e: KeyboardEvent) {
		if (!editing || e.ctrlKey || e.metaKey || e.altKey) return;
		const target = e.target as HTMLElement | null;
		if (target?.closest('input, textarea, select')) return;
		if (e.key === 'n' || e.key === 'N') {
			e.preventDefault();
			void nextUnchecked();
		}
	}

	function addYear() {
		const year = Number(newYear);
		if (Number.isInteger(year) && year >= 1900 && year <= 2200) {
			extraYears = [...extraYears, year];
			newYear = '';
		} else {
			status = { kind: 'failed', refusal: new server.Refusal('invalid_entry'), retry: null };
		}
	}

	/** E03-REQ-51 — who set a judgment, when, under which method, from which facts. */
	async function showDetails(field: server.JudgmentField) {
		refusal = await attempt(async () => {
			details = { field, read: await server.readJudgment(id, field) };
		});
	}

	function judgmentName(field: server.JudgmentField): string {
		switch (field) {
			case 'judged_avg_high_pe':
				return t('study-j-judged-avg-high-pe');
			case 'judged_avg_low_pe':
				return t('study-j-judged-avg-low-pe');
			case 'estimated_high_eps':
				return t('study-j-estimated-high-eps');
			case 'estimated_low_eps':
				return t('study-j-estimated-low-eps');
			case 'projected_sales_growth_pct':
				return t('study-j-projected-sales-growth-pct');
			case 'projected_eps_growth_pct':
				return t('study-j-projected-eps-growth-pct');
			case 'recent_severe_low':
				return t('study-j-recent-severe-low');
			case 'present_full_year_dividend':
				return t('study-j-present-full-year-dividend');
			case 'forecast_low_option':
				return t('study-j-forecast-low-option');
			case 'excluded_years':
				return t('study-j-excluded-years');
			default:
				return t('study-j-rationale');
		}
	}

	function optionName(letter: server.ForecastLowOption): string {
		if (letter === 'a') return t('study-j-option-a');
		if (letter === 'b') return t('study-j-option-b');
		if (letter === 'c') return t('study-j-option-c');
		return t('study-j-option-d');
	}

	function tagName(tag: server.FactCell['tag']): string {
		if (tag === 'validated') return t('study-tag-validated');
		if (tag === 'to_review') return t('study-tag-to-review');
		return t('study-tag-none');
	}

	function figureName(kind: string): string {
		return (server.YEARLY_KINDS as readonly string[]).includes(kind) ? kindName(kind as Kind) : kind;
	}

	let downloading = $state(false);
	/** The PDF of the study as a download; on a refusal, the page says why (E03-REQ-117). */
	async function downloadPdf() {
		if (downloading) return;
		downloading = true;
		const failed = await attempt(async () => {
			const { pdf, name } = await server.readStudyPdf(id);
			const address = URL.createObjectURL(pdf);
			const link = document.createElement('a');
			link.href = address;
			link.download = name;
			link.click();
			setTimeout(() => URL.revokeObjectURL(address), 60_000);
		});
		if (failed) refusal = failed;
		downloading = false;
	}

	async function refresh() {
		if (refreshing) return;
		refreshing = true;
		done = null;
		refusal = await attempt(async () => {
			await server.refreshPrice(id);
			const before = study ? verdictSummary(study) : '';
			await read();
			// A new price recalculates the verdict: said once, like after an entry.
			announce(before);
			done = t('study-price-refreshed');
		});
		refreshing = false;
	}

	/** The fold state is kept for this member and this study (E03-REQ-22). */
	async function toggle(section: number) {
		const before = folded;
		const fold = !folded.includes(section);
		folded = fold ? [...folded, section] : folded.filter((s) => s !== section);
		const failed = await attempt(() => server.saveFold(id, section, fold));
		// The page shows only what the server kept.
		if (failed) {
			folded = before;
			refusal = failed;
		}
	}

	function kindName(kind: Kind): string {
		switch (kind) {
			case 'sales':
				return t('study-kind-sales');
			case 'eps':
				return t('study-kind-eps');
			case 'high_price':
				return t('study-kind-high-price');
			case 'low_price':
				return t('study-kind-low-price');
			case 'dividend_per_share':
				return t('study-kind-dividend');
			case 'pre_tax_profit':
				return t('study-kind-pre-tax-profit');
			case 'book_value_per_share':
				return t('study-kind-book-value');
		}
	}

	function sourceName(cell: { source: 'provider' | 'typed'; provider?: string }): string {
		return cell.source === 'typed' ? t('study-source-typed') : t('study-source-provider');
	}

	function lineText(line: server.Line): string {
		if ('growth' in line) {
			return t('study-line', {
				growth: amount(line.growth),
				spread: amount(line.spread),
				first: String(line.first),
				last: String(line.last)
			});
		}
		if (line.reason === 'not_positive') return t('study-line-not-positive', { year: String(line.year) });
		if (line.reason === 'too_few_years') return t('study-line-too-few-years', { kept: line.kept });
		return t('study-line-out-of-range');
	}

	function trendText(trend: server.Trend): string {
		if (trend === 'up') return t('study-trend-up');
		if (trend === 'even') return t('study-trend-even');
		if (trend === 'down') return t('study-trend-down');
		return none();
	}

	function stateText(state: server.Study['state']): string {
		if (state === 'validated') return t('study-state-validated');
		if (state === 'changed') return t('study-state-changed');
		return t('study-state-draft');
	}

	const sections = $derived([
		{ number: 1, title: t('study-s1-title') },
		{ number: 2, title: t('study-s2-title') },
		{ number: 3, title: t('study-s3-title') },
		{ number: 4, title: t('study-s4-title') },
		{ number: 5, title: t('study-s5-title') }
	]);

	/** The line shown in place of a folded section. */
	function summary(section: number): string {
		if (!f) return t('study-figures-unavailable');
		switch (section) {
			case 1:
				return t('study-s1-summary', { sales: pct(f.s1.sales_growth), eps: pct(f.s1.eps_growth) });
			case 2:
				return t('study-s2-summary', { a: pct(f.s2.avg_a), b: pct(f.s2.avg_b) });
			case 3:
				return t('study-s3-summary', { average: n(f.s3.avg_pe), current: n(f.s3.current_pe) });
			case 4:
				return t('study-s4-summary', {
					high: n(f.s4.forecast_high),
					low: n(f.s4.forecast_low),
					ratio: ratioText(f.s4.ratio)
				});
			default:
				return t('study-s5-summary', { total: pct(f.s5.total_return) });
		}
	}

	const cellClass =
		'w-full rounded px-1 py-0.5 text-right tabular-nums hover:bg-surface aria-[pressed=true]:bg-primary/10';
	const th = 'px-2 py-1 text-right font-medium';
	const td = 'px-2 py-1 text-right tabular-nums';
</script>

<svelte:window onkeydown={pageKey} oninput={pageInput} />

<!-- Screens, section 6 — every draggable line has a labelled number field beside its chart: drag
     and type stay in step (E03-REQ-85). -->
{#snippet lineFields(fields: server.LineJudgment[])}
	{#if fieldsShown}
		<p class="mt-2 text-muted">{t('chart-edit-hint')}</p>
		<div class="mt-2 flex flex-wrap gap-4">
			{#each fields as field (field)}
				<label class="flex flex-col">
					<span>{t('chart-line-of', { judgment: judgmentName(field) })}</span>
					<Entry
						id="line-{field}"
						value={editable(lineValue(field), decimal)}
						readonly={!editing}
						confirm={(text) => confirmJudgment(field, text)}
						class="w-32 rounded border border-field px-2 py-1 text-right read-only:bg-surface"
					/>
				</label>
			{/each}
		</div>
	{/if}
{/snippet}

<svelte:head>
	<title>{study ? (study.company_name ?? study.symbol) : t('studies-title')} · {t('app-name')}</title>
</svelte:head>

<div role="alert">
	{#if refusal}
		<p class="mb-4 rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
	{/if}
</div>
<div role="status">
	{#if done}<p class="mb-4 text-sm">{done}</p>{/if}
</div>

{#if study}
	<!-- Header of the form -->
	<header class="rounded-lg border border-line bg-white px-4 py-3">
		<div class="flex flex-wrap items-start justify-between gap-4">
			<div>
				<p class="text-sm text-muted">{t('study-form-title')}</p>
				<h1 class="text-2xl font-semibold">{study.company_name ?? study.symbol}</h1>
			</div>
			<div class="flex flex-wrap items-center gap-3">
				<!-- E03-REQ-117 — any reader downloads the study, in their own language; a refusal is
				     said on the page. A phone reads it too (UX review 2026-12-18, item 18). -->
				<button
					type="button"
					onclick={downloadPdf}
					disabled={downloading}
					title={t('study-pdf-hint')}
					class="min-h-6 text-sm text-primary underline disabled:opacity-60 max-sm:min-h-8"
				>
					{t('study-pdf')}
				</button>
				<!-- The state as a filled tag, not a button (UX review, item 6). -->
				<p class="rounded-full bg-line px-3 py-0.5 text-sm font-medium max-sm:hidden" data-state-tag>
					{stateText(study.state)}
				</p>
			</div>
		</div>
		<!-- E03-REQ-116 — a narrow screen keeps the name of the study, not its details. -->
		<dl
			class="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm max-sm:hidden sm:grid-cols-[auto_1fr_auto_1fr]"
		>
			<dt class="text-muted">{t('watchlist-symbol')}</dt>
			<dd>{study.symbol}</dd>
			<dt class="text-muted">{t('watchlist-exchange')}</dt>
			<dd>{study.exchange ?? none()}</dd>
			<dt class="text-muted">{t('watchlist-quote-currency')}</dt>
			<dd>{study.quote_currency}</dd>
			<dt class="text-muted">{t('watchlist-statement-currency')}</dt>
			<dd>{study.statement_currency ?? none()}</dd>
			<dt class="text-muted">{t('study-price')}</dt>
			<dd>
				{#if study.price}
					{t('study-price-of', {
						value: amount(study.price.value),
						currency: study.price.currency,
						date: shortDay(study.price.date)
					})}
				{:else}
					{none()}
				{/if}
			</dd>
			<dt class="text-muted">{t('study-trailing-eps')}</dt>
			<dd>
				{#if study.trailing_eps}
					{t('study-trailing-eps-of', {
						value: amount(study.trailing_eps.value),
						currency: study.trailing_eps.currency,
						end: shortDay(study.trailing_eps.end)
					})}
				{:else}
					{none()}
				{/if}
			</dd>
			<dt class="text-muted">{t('study-prepared')}</dt>
			<dd>{t('study-prepared-by', { name: study.created_by, date: shortMoment(study.created_at) })}</dd>
		</dl>
		{#if study.statement_currency && study.statement_currency !== study.quote_currency}
			<p class="mt-3 text-sm max-sm:hidden">
				{t('study-currencies-differ', {
					statements: study.statement_currency,
					quote: study.quote_currency
				})}
			</p>
		{/if}
		{#if study.typed_currency}
			<p class="mt-3 text-sm max-sm:hidden">
				{t('study-typed-currency', { quote: study.quote_currency, typed: study.typed_currency })}
			</p>
		{/if}
		{#if changes}
			<!-- E03-REQ-116 — no entry on a narrow screen: no "Edit", no typed price. -->
			<div class="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2 max-sm:hidden">
				<button
					type="button"
					onclick={refresh}
					disabled={refreshing}
					class="rounded border border-field px-3 py-1 text-sm hover:bg-surface disabled:opacity-60"
				>
					{t('study-refresh-price')}
				</button>
				{#if fieldsShown}
					<!-- The label stands on the line of its field and of "Refresh price" (UX review, item 17). -->
					<label class="flex items-center gap-2 text-sm">
						<span>{t('study-typed-price')}</span>
						<Entry
							id="typed-price"
							value=""
							readonly={!editing}
							confirm={(text) => confirmPrice(text)}
							class="w-32 rounded border border-field px-2 py-1 text-right read-only:bg-surface"
						/>
					</label>
				{/if}
				{#if editing}
					<!-- The tools of the holder follow below the header. -->
				{:else if study.editor && !study.editor.you}
					<!-- E03-REQ-53 — another member holds the lock: "Edit" is there, disabled; its reason
					     is the holder band just below, said once (UX review 2026-12-18, item 7). -->
					<button
						type="button"
						disabled
						aria-describedby="holder-band"
						class="rounded border border-field bg-white px-3 py-1 text-sm text-muted"
					>
						{t('study-edit')}
					</button>
				{:else if !study.editor}
					<button
						type="button"
						onclick={startEditing}
						class="rounded bg-primary px-3 py-1 text-sm text-white hover:opacity-90"
					>
						{ended ? t('study-edit-again') : t('study-edit')}
					</button>
				{/if}
			</div>
		{/if}
	</header>

	<!-- The bands of the lock. None takes the focus (E03-REQ-66). -->
	<div role="status" class="text-sm max-sm:hidden">
		{#if signedOut}
			<div class="mt-4 rounded-lg border border-error bg-error-soft px-4 py-2 text-error">
				<p>{t('study-signed-out')}</p>
				<button
					type="button"
					onclick={() => session.noticeEnded(new server.Refusal('not_signed_in'))}
					class="mt-1 rounded border border-field bg-white px-3 py-1 text-ink hover:bg-surface"
				>
					{t('study-sign-in-here')}
				</button>
			</div>
		{/if}
		{#if offline && fieldsShown}
			<p class="mt-4 rounded-lg border border-error bg-error-soft px-4 py-2 text-error">
				{t('study-offline')}
			</p>
		{/if}
		{#if editing && endsAt && endsAt.left <= 120_000}
			<!-- E03-REQ-56 — two minutes before the end without input: a warning by its word, its sign
			     and its colour, never by colour alone, with a countdown that a screen reader does not
			     hear each second (UX review 2026-12-18, item 8). The zone hues stay for the zones. -->
			<p
				class="mt-4 flex flex-wrap items-center gap-2 rounded-lg border-2 border-error bg-error-soft px-4 py-2"
				data-warning
			>
				<span aria-hidden="true" class="text-error">⚠</span>
				<strong>{t('study-attention')}</strong>
				{t('study-ends-at', { time: when(endsAt.at) })}
				<span aria-hidden="true" class="tabular-nums" data-countdown>{countdown(endsAt)}</span>
				<button
					type="button"
					onclick={keepEditing}
					class="rounded border border-field bg-white px-3 py-1 hover:bg-surface"
				>
					{t('study-keep-editing')}
				</button>
			</p>
		{/if}
		{#if ended}
			<!-- E03-REQ-58, 63 — when and why; the fields stay below, read-only. -->
			<div class="mt-4 rounded-lg border border-line bg-surface px-4 py-2">
				<p>{endedText(ended)}</p>
				<p class="mt-1">{t('study-ended-fields')}</p>
				<button
					type="button"
					onclick={closeEnded}
					class="mt-1 rounded border border-field bg-white px-3 py-1 hover:bg-surface"
				>
					{t('study-details-close')}
				</button>
			</div>
		{/if}
		{#if study.editor && !editing}
			<p class="mt-4 flex flex-wrap items-center gap-2 rounded-lg border border-line bg-surface px-4 py-2">
				{#if study.editor.you}
					<!-- E03-REQ-60 — the same member, in another tab. -->
					{t('study-other-tab')}
					<button
						type="button"
						onclick={startEditing}
						class="rounded border border-field bg-white px-3 py-1 hover:bg-surface"
					>
						{t('study-edit-here')}
					</button>
				{:else if administrator}
					<span id="holder-band">{t('study-held-admin', { name: study.editor.name, since: when(study.editor.since) })}</span>
					<button
						type="button"
						onclick={endTheirEditing}
						class="rounded border border-field bg-white px-3 py-1 hover:bg-surface"
					>
						{t('study-end-editing')}
					</button>
				{:else if changes}
					<!-- E03-REQ-52 — the studies level reads and adds a note (E03-REQ-106). -->
					<span id="holder-band">{t('study-held-note', { name: study.editor.name, since: when(study.editor.since) })}</span>
				{:else}
					<!-- E03-REQ-52 — the read-only level reads. -->
					<span id="holder-band">{t('study-held', { name: study.editor.name, since: when(study.editor.since) })}</span>
				{/if}
			</p>
		{/if}
		{#if asking}
			<dialog
				bind:this={askingDialog}
				onclose={() => (asking = null)}
				aria-labelledby="end-question"
				class="m-auto max-w-md rounded-lg border border-line bg-white p-4 backdrop:bg-black/30"
			>
				<p id="end-question">{asking.question}</p>
				<div class="mt-4 flex justify-end gap-2">
					<button
						type="button"
						onclick={() => askingDialog?.close()}
						class="rounded border border-field bg-white px-3 py-1 hover:bg-surface"
					>
						{t('study-end-cancel')}
					</button>
					<button
						type="button"
						onclick={endConfirmed}
						class="rounded border border-field bg-white px-3 py-1 hover:bg-surface"
					>
						{t('study-end-confirm')}
					</button>
				</div>
			</dialog>
		{/if}
		{#if newer}
			<!-- E03-REQ-66 — the values shown stay until the reader asks. -->
			<p class="mt-4 flex flex-wrap items-center gap-2 rounded-lg border border-line bg-surface px-4 py-2">
				{t('study-newer', { name: newer })}
				<button
					type="button"
					onclick={showNewer}
					class="rounded border border-field bg-white px-3 py-1 hover:bg-surface"
				>
					{t('study-show-them')}
				</button>
			</p>
		{/if}
	</div>

	<!-- E03-REQ-77 — the verdict bar stays in view at the top of the study, with the tools of the
	     lock holder below it. -->
	<div
		class="sticky top-0 z-10 mt-4 flex flex-col gap-2 bg-surface pb-1"
		bind:offsetHeight={stickyHeight}
		data-sticky
	>
		<VerdictBar study={shown ?? study} />
		{#if concerns.length > 0}
			<!-- E03-REQ-109, 112 — each concern stands beside the verdict until it is withdrawn; it
			     never blocks the validation. -->
			<section
				aria-label={t('notes-concerns')}
				class="rounded-lg border-2 border-ink bg-white px-4 py-2 text-sm"
				data-concerns
			>
				<ul class="flex flex-col gap-1">
					{#each concerns as concern (concern.id)}
						<!-- The whole concern wraps, on a phone too (UX review, item 5). -->
						<li class="break-words">
							<a class="underline underline-offset-4" href="#note-{concern.id}"
								>{t('notes-concern-of', { name: concern.author, date: shortMoment(concern.at) })}</a
							>
							{concern.text}
						</li>
					{/each}
				</ul>
			</section>
		{/if}
	{#if editing}
		<!-- The tools of the lock holder, and the status line of the entries (E03-REQ-37). -->
		<div class="rounded-lg border border-line bg-white px-4 py-2 text-sm max-sm:hidden">
			<div class="flex flex-wrap items-center gap-2">
				<button
					type="button"
					onclick={() => nextUnchecked()}
					aria-keyshortcuts="n"
					class="rounded border border-field px-3 py-1 hover:bg-surface"
				>
					{t('study-next-unchecked')}
				</button>
				<button
					type="button"
					onclick={undoLast}
					class="rounded border border-field px-3 py-1 hover:bg-surface"
				>
					{t('study-undo')}
				</button>
				<button
					type="button"
					onclick={finishEditing}
					class="rounded border border-field px-3 py-1 hover:bg-surface"
				>
					{t('study-finish')}
				</button>
				<p role="status" class="ml-auto flex items-center gap-2">
					{#if status?.kind === 'saving'}
						<span>{t('study-saving')}</span>
					{:else if status?.kind === 'saved'}
						<span>{t('study-saved-at', { time: shortTime(status.at) })}</span>
					{:else if status?.kind === 'failed'}
						<span class="text-error">{t('study-not-saved')} — {status.refusal.text()}</span>
						{#if status.retry}
							<button
								type="button"
								onclick={status.retry}
								class="rounded border border-field min-h-6 px-2 max-sm:min-h-8 hover:bg-surface"
							>
								{t('study-retry')}
							</button>
						{/if}
					{/if}
					{#if allChecked}
						<span>{t('study-all-checked')}</span>
					{/if}
				</p>
			</div>
			<p class="mt-1 text-muted">{t('study-editing-hint')}</p>
			<!-- E03-REQ-91, 92 — what blocks the validation, each item leading to its place;
			     "Validate" waits until the list is empty. A visible title with the count, one item a
			     line, and a disabled "Validate" in grey outline with readable text (UX review
			     2026-12-18, item 2). -->
			<div class="mt-2 flex flex-wrap items-start gap-x-4 gap-y-2 border-t border-line pt-2">
				<button
					type="button"
					onclick={validateStudy}
					disabled={blockers.length > 0}
					aria-describedby="validation-blockers"
					class="rounded border border-primary bg-primary px-3 py-1 text-white hover:opacity-90 disabled:border-field disabled:bg-white disabled:text-muted disabled:hover:opacity-100"
				>
					{t('validation-validate')}
				</button>
				<div id="validation-blockers">
					{#if blockers.length === 0}
						<p>{t('validation-nothing-blocks')}</p>
					{:else}
						<p id="validation-blockers-title" class="font-semibold">
							{t('validation-blockers-title', { count: blockers.length })}
						</p>
						<ul class="mt-1 flex flex-col gap-1" aria-labelledby="validation-blockers-title">
							{#each blockers as item (item.key)}
								<li class="flex items-center gap-1">
									{#if item.place.kind === 'already_validated' || item.place.kind === 'not_full'}
										<!-- No place to go: the state, said in text. -->
										<span>{item.text}</span>
									{:else}
										<button
											type="button"
											class="text-primary underline underline-offset-4"
											onclick={() => goTo(item.place)}>{item.text}</button
										>
									{/if}
									{#if item.place.kind === 'stale_price' || item.place.kind === 'missing_price'}
										<button
											type="button"
											onclick={refresh}
											disabled={refreshing}
											class="rounded border border-field min-h-6 px-2 max-sm:min-h-8 hover:bg-surface disabled:opacity-60"
										>
											{t('study-refresh-price')}
										</button>
									{/if}
								</li>
							{/each}
						</ul>
					{/if}
				</div>
			</div>
		</div>
	{/if}
	</div>
	<p id="verdict-announced" class="sr-only" aria-live="polite">{announced}</p>
	<div class="max-sm:hidden">
		<Comparison study={shown ?? study} />
	</div>

	<!-- E03-REQ-45 to 51 — the judgments of the study, typed by the lock holder. -->
	<section class="mt-6 rounded-lg border border-line bg-white px-4 py-3" aria-labelledby="judgments-title">
		<h2 id="judgments-title" class="text-lg font-semibold">{t('study-judgments')}</h2>
		<p class="text-sm text-muted">{t('study-judgments-rule')}</p>
		<!-- E03-REQ-116 — on a narrow screen the judgments are for reading, even for the lock holder,
		     whose tools are hidden there: each value under its name, so a long one does not wrap word
		     by word; the fields are for a wide screen. -->
		<dl
			class="mt-3 grid grid-cols-[auto_1fr_auto] items-center gap-x-4 gap-y-2 text-sm max-sm:grid-cols-[1fr_auto] max-sm:gap-y-0"
		>
			{#each server.DECIMAL_JUDGMENTS as field (field)}
				{@const value = lineValue(field)}
				<dt class="max-sm:col-span-2 max-sm:mt-2 max-sm:text-muted">
					{#if fieldsShown}
						<label for="j-{field}">{judgmentName(field)}</label>
					{:else}
						{judgmentName(field)}
					{/if}
				</dt>
				<dd>
					{#if fieldsShown}
						<Entry
							id="j-{field}"
							value={editable(value, decimal)}
							readonly={!editing}
							confirm={(text) => confirmJudgment(field, text)}
							class="w-32 rounded border border-field px-2 py-1 text-right read-only:bg-surface max-sm:hidden"
						/>
						<span class="sm:hidden" data-judgment={field}>{value == null ? none() : amount(value)}</span>
					{:else}
						{value == null ? none() : amount(value)}
					{/if}
				</dd>
				<dd>
					<button
						type="button"
						class="rounded border border-field min-h-6 px-2 max-sm:min-h-8 hover:bg-surface"
						aria-label={t('study-j-details-of', { judgment: judgmentName(field) })}
						onclick={() => showDetails(field)}>{t('study-j-details')}</button
					>
				</dd>
				{#if f && (field === 'projected_sales_growth_pct' || field === 'projected_eps_growth_pct')}
					<!-- E03-REQ-68 to 76 — while the growth is not judged, the line's growth is proposed
					     beside it, with its warnings in text, never blocking; without a line, the reason.
					     The proposal is never a judgment until the lock holder accepts or types one. -->
					{@const earnings = field === 'projected_eps_growth_pct'}
					{@const proposal = earnings ? f.s1.eps_proposal : f.s1.sales_proposal}
					{@const line = earnings ? f.s1.eps_line : f.s1.sales_line}
					{@const gap = earnings ? f.s1.eps_gap : null}
					{@const reason = value == null && !proposal && !('growth' in line)}
					{#if (value == null && proposal) || reason || gap != null}
						<dd class="col-span-3 -mt-1 flex flex-wrap max-sm:col-span-2 max-sm:mt-0 items-center gap-x-3 gap-y-1 text-sm">
							{#if value == null && proposal}
								<span class="underline decoration-dotted underline-offset-4">{proposalText(proposal)}</span>
								{#if editing}
									<button
										type="button"
										class="rounded border border-field min-h-6 px-2 max-sm:min-h-8 hover:bg-surface max-sm:hidden"
										aria-label={t('study-accept-of', { judgment: judgmentName(field) })}
										onclick={() => acceptProposal(field)}>{t('study-accept')}</button
									>
								{/if}
								{#each warningTexts(proposal) as warning (warning)}
									<span class="rounded border border-field px-1">{warning}</span>
								{/each}
							{:else if reason}
								<span>{lineText(line)}</span>
							{/if}
							{#if gap != null}
								<span>{gapText(gap)}</span>
							{/if}
						</dd>
					{/if}
				{/if}
			{/each}
			<dt class="max-sm:col-span-2 max-sm:mt-2 max-sm:text-muted">{judgmentName('forecast_low_option')}</dt>
			<dd>
				{#if editing}
					<span class="sm:hidden" data-judgment="forecast_low_option"
						>{optionName(study.judgment.option)}</span
					>
					<fieldset onfocusout={optionLeave} class="max-sm:hidden">
						<legend class="sr-only">{judgmentName('forecast_low_option')}</legend>
						{#each ['a', 'b', 'c', 'd'] as const as letter (letter)}
							<label class="flex min-h-6 items-center gap-2">
								<input
									class="size-4"
									type="radio"
									name="forecast-low-option"
									value={letter}
									checked={study.judgment.option === letter}
									onchange={optionChange}
									onkeydown={optionKey}
								/>
								{optionName(letter)}
							</label>
						{/each}
					</fieldset>
				{:else}
					{optionName(study.judgment.option)}
				{/if}
			</dd>
			<dd>
				<button
					type="button"
					class="rounded border border-field min-h-6 px-2 max-sm:min-h-8 hover:bg-surface"
					aria-label={t('study-j-details-of', { judgment: judgmentName('forecast_low_option') })}
					onclick={() => showDetails('forecast_low_option')}>{t('study-j-details')}</button
				>
			</dd>
			<dt class="max-sm:col-span-2 max-sm:mt-2 max-sm:text-muted">{judgmentName('excluded_years')}</dt>
			<dd>
				{#if editing && study.years.length > 0}
					<span class="sm:hidden" data-judgment="excluded_years"
						>{study.judgment.excluded_years.length === 0
							? t('study-j-excluded-none')
							: study.judgment.excluded_years.join(', ')}</span
					>
					<fieldset class="flex flex-wrap gap-x-4 max-sm:hidden">
						<legend class="sr-only">{judgmentName('excluded_years')}</legend>
						{#each study.years as year (year.year)}
							<label class="flex min-h-6 items-center gap-2">
								<input
									class="size-4"
									type="checkbox"
									checked={study.judgment.excluded_years.includes(year.year)}
									onchange={(e) =>
										save({ kind: 'excluded', year: year.year, excluded: e.currentTarget.checked })}
								/>
								{t('study-j-exclude-year', { year: String(year.year) })}
							</label>
						{/each}
					</fieldset>
				{:else if study.judgment.excluded_years.length === 0}
					{t('study-j-excluded-none')}
				{:else}
					{study.judgment.excluded_years.join(', ')}
				{/if}
			</dd>
			<dd>
				<button
					type="button"
					class="rounded border border-field min-h-6 px-2 max-sm:min-h-8 hover:bg-surface"
					aria-label={t('study-j-details-of', { judgment: judgmentName('excluded_years') })}
					onclick={() => showDetails('excluded_years')}>{t('study-j-details')}</button
				>
			</dd>
			<dt class="max-sm:col-span-2 max-sm:mt-2 max-sm:text-muted">
				{#if fieldsShown}
					<label for="j-rationale">{judgmentName('rationale')}</label>
				{:else}
					{judgmentName('rationale')}
				{/if}
			</dt>
			<dd>
				{#if fieldsShown}
					<Entry
						id="j-rationale"
						multiline
						value={study.judgment.rationale ?? ''}
						readonly={!editing}
						confirm={(text) => save({ kind: 'rationale', text })}
						class="h-24 w-full rounded border border-field px-2 py-1 read-only:bg-surface max-sm:hidden"
					/>
					<p class="whitespace-pre-line sm:hidden" data-judgment="rationale">{study.judgment.rationale ?? none()}</p>
				{:else}
					<p class="whitespace-pre-line">{study.judgment.rationale ?? none()}</p>
				{/if}
			</dd>
			<dd>
				<button
					type="button"
					class="rounded border border-field min-h-6 px-2 max-sm:min-h-8 hover:bg-surface"
					aria-label={t('study-j-details-of', { judgment: judgmentName('rationale') })}
					onclick={() => showDetails('rationale')}>{t('study-j-details')}</button
				>
			</dd>
		</dl>
		<div aria-live="polite">
			{#if details}
				<section
					class="mt-3 rounded border border-field bg-surface px-3 py-2 text-sm"
					aria-labelledby="judgment-details-title"
				>
					<div class="flex items-start justify-between gap-4">
						<h3 id="judgment-details-title" class="font-semibold">
							{t('study-j-details-of', { judgment: judgmentName(details.field) })}
						</h3>
						<button
							type="button"
							class="rounded border border-field min-h-6 px-2 max-sm:min-h-8 hover:bg-white"
							onclick={() => (details = null)}>{t('study-details-close')}</button
						>
					</div>
					{#if details.read.basis}
						{@const basis = details.read.basis}
						<dl class="mt-2 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
							<dt class="text-muted">{t('study-j-set-by')}</dt>
							<dd>{basis.author}</dd>
							<dt class="text-muted">{t('study-j-set-at')}</dt>
							<dd>{shortMoment(basis.at)}</dd>
							<dt class="text-muted">{t('study-j-method')}</dt>
							<dd>{basis.method_version}</dd>
							<dt class="text-muted">{t('study-j-facts')}</dt>
							<dd>
								{#if details.read.facts.length === 0}
									{t('study-j-no-facts')}
								{:else}
									<ul class="columns-1 sm:columns-2">
										{#each details.read.facts as fact (`${fact.kind}-${fact.period}-${fact.revision}`)}
											<li>
												{t('study-j-fact', {
													figure: figureName(fact.kind),
													period: fact.period,
													value: amount(fact.value),
													currency: fact.currency,
													revision: fact.revision
												})}
											</li>
										{/each}
									</ul>
								{/if}
							</dd>
						</dl>
					{:else}
						<p class="mt-2">{t('study-j-not-set')}</p>
					{/if}
				</section>
			{/if}
		</div>
	</section>

	<!-- E03-REQ-106 to 111 — the notes, read by every member, added by the studies level. -->
	<Notes
		study={study.id}
		notes={study.notes}
		write={changes}
		onnotes={(notes) => {
			if (study) study.notes = notes;
		}}
	/>

	{#if !f}
		<p class="mt-4 text-sm max-sm:hidden">{t('study-figures-unavailable')}</p>
	{:else if f.low_confidence}
		<p class="mt-4 text-sm max-sm:hidden">{t('study-low-confidence')}</p>
	{/if}

	{#each sections as section (section.number)}
		{@const isFolded = folded.includes(section.number)}
		<!-- E03-REQ-116 — sections 1 to 5, their grid and their charts: not on a narrow screen. -->
		<section
			class="mt-6 rounded-lg border border-line bg-white max-sm:hidden"
			aria-labelledby="s{section.number}-title"
		>
			<h2 id="s{section.number}-title" class="text-lg font-semibold">
				<button
					type="button"
					class="flex w-full items-center gap-2 px-4 py-3 text-left"
					aria-expanded={!isFolded}
					aria-controls="s{section.number}-body"
					onclick={() => toggle(section.number)}
				>
					<span aria-hidden="true" class="w-4 text-muted">{isFolded ? '▸' : '▾'}</span>
					{section.number}. {section.title}
				</button>
			</h2>
			<!-- The element that the title controls stays, folded or not. -->
			<div id="s{section.number}-body">
			{#if isFolded}
				<p class="px-4 pb-3 text-sm text-muted">{summary(section.number)}</p>
			{:else}
				<div class="overflow-x-auto px-4 pb-4 text-sm">
					{#if section.number === 1}
						{#if f}
							<dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
								<dt>{t('study-s1-historical-sales')}</dt>
								<dd>{pct(f.s1.sales_growth)} · {lineText(f.s1.sales_line)}</dd>
								<dt>{t('study-s1-projected-sales')}</dt>
								<dd>{pct(f.s1.projected_sales_growth)}</dd>
								<dt>{t('study-s1-historical-eps')}</dt>
								<dd>{pct(f.s1.eps_growth)} · {lineText(f.s1.eps_line)}</dd>
								<dt>{t('study-s1-projected-eps')}</dt>
								<dd>{pct(f.s1.projected_eps_growth)}</dd>
							</dl>
						{/if}
						{#if shown?.chart && study.chart}
							<GrowthChart
								chart={shown.chart}
								frame={study.chart}
								values={{
									projected_sales_growth_pct: lineValue('projected_sales_growth_pct'),
									projected_eps_growth_pct: lineValue('projected_eps_growth_pct')
								}}
								{editing}
								names={{
									projected_sales_growth_pct: judgmentName('projected_sales_growth_pct'),
									projected_eps_growth_pct: judgmentName('projected_eps_growth_pct')
								}}
								onmove={moveLine}
								onsettle={settleLine}
							/>
							{@render lineFields(['projected_sales_growth_pct', 'projected_eps_growth_pct'])}
						{/if}
						<h3 class="mt-4 font-semibold">{t('study-facts')}</h3>
						{#if rows.length === 0}
							<p class="mt-2">{t('study-no-facts')}</p>
						{/if}
						{#if editing}
							<div class="mt-2 flex items-end gap-2">
								<label class="flex flex-col">
									<span>{t('study-add-year-label')}</span>
									<input
										id="add-year"
										type="text"
										inputmode="numeric"
										bind:value={newYear}
										class="w-24 rounded border border-field px-2 py-1"
									/>
								</label>
								<button
									type="button"
									onclick={addYear}
									class="rounded border border-field px-3 py-1 hover:bg-surface"
								>
									{t('study-add-year')}
								</button>
							</div>
						{/if}
						{#if rows.length > 0}
							<p class="mt-1 text-muted">
								{t('study-facts-hint', { mark: t('study-mark-provider') })}
							</p>
							<!-- A figure not checked yet is tinted and underlined dotted: never by colour
							     alone, and not "?", which means "to review" (UX review 2026-12-18, item 9). -->
							<p class="mt-1 text-muted">
								<span class="unchecked rounded px-1 text-ink" aria-hidden="true">123</span>
								{t('study-facts-unchecked')}
							</p>
							<table class="mt-2 w-full border-collapse">
								<thead class="border-b border-line">
									<tr>
										<th scope="col" class="px-2 py-1 text-left font-medium">{t('study-year')}</th>
										{#each server.YEARLY_KINDS as kind (kind)}
											<th scope="col" class={th}>{kindName(kind)}</th>
										{/each}
									</tr>
								</thead>
								<tbody class="divide-y divide-line">
									{#each rows as year (year.year)}
										<tr>
											<th scope="row" class="px-2 py-1 text-left font-medium">{year.year}</th>
											{#each server.YEARLY_KINDS as kind (kind)}
												{@const cell = year.cells[kind]}
												<td class="px-1 py-0.5">
													{#if typing?.year === year.year && typing?.kind === kind}
														<Entry
															id="typing-{year.year}-{kind}"
															value={editable(cell?.exact ?? null, decimal)}
															initial={typing.initial}
															readonly={!editing}
															autofocus
															label={t('study-details-title', {
																figure: kindName(kind),
																year: String(year.year)
															})}
															confirm={(text, how) => confirmFigure(year.year, kind, text, how)}
															onescape={() => closeTyping('escape')}
															onsame={(how) => closeTyping(how)}
															class="w-full min-w-20 rounded border border-primary px-1 py-0.5 text-right"
														/>
													{:else if cell}
														<button
															type="button"
															id="cell-{year.year}-{kind}"
															class="{cellClass} {cell.tag ? '' : 'unchecked'}"
															aria-pressed={opened?.year === year.year && opened?.kind === kind}
															onclick={() => (opened = { year: year.year, kind })}
															onfocus={() => editing && (opened = { year: year.year, kind })}
															ondblclick={() => editing && startTyping(year.year, kind, cell)}
															onkeydown={(e) => cellKey(e, year.year, kind, cell)}
														>
															{amount(cell.value)}<sup aria-hidden="true" class="ml-0.5 text-[0.6rem] text-muted"
																>{cell.source === 'typed'
																	? t('study-mark-typed')
																	: t('study-mark-provider')}</sup
															>{#if cell.tag}<span
																	aria-hidden="true"
																	class="ml-0.5 font-semibold {cell.tag === 'validated'
																		? 'text-ink'
																		: 'text-muted'}">{cell.tag === 'validated' ? '✓' : '?'}</span
																>{/if}
															<span class="sr-only"
																>{cell.tag
																	? t('study-cell-label-tagged', {
																			figure: kindName(kind),
																			year: String(year.year),
																			source: sourceName(cell),
																			tag: tagName(cell.tag)
																		})
																	: t('study-cell-label', {
																			figure: kindName(kind),
																			year: String(year.year),
																			source: sourceName(cell)
																		})}</span
															>{#if !cell.tag}<!-- The tint said in words to a screen reader. --><span
																	class="sr-only"
																	data-unchecked-word>{' '}{t('study-cell-unchecked')}</span
																>{/if}
														</button>
													{:else if editing}
														<button
															type="button"
															id="cell-{year.year}-{kind}"
															class="{cellClass} text-muted italic"
															ondblclick={() => (typing = { year: year.year, kind })}
															onkeydown={(e) => cellKey(e, year.year, kind, null)}
														>
															{t('study-missing')}<span class="sr-only"
																>{t('study-cell-label-missing', {
																	figure: kindName(kind),
																	year: String(year.year)
																})}</span
															>
														</button>
													{:else}
														<span class="block text-right text-muted italic">{t('study-missing')}</span>
													{/if}
												</td>
											{/each}
										</tr>
									{/each}
								</tbody>
							</table>
							<!-- While editing, the details follow the focused cell: they are not read out each time. -->
							<div aria-live={editing ? 'off' : 'polite'}>
								{#if opened && openedCell}
									<section
										class="mt-3 rounded border border-field bg-surface px-3 py-2"
										aria-labelledby="details-title"
									>
										<div class="flex items-start justify-between gap-4">
											<h4 id="details-title" class="font-semibold">
												{t('study-details-title', {
													figure: kindName(opened.kind),
													year: String(opened.year)
												})}
											</h4>
											<button
												type="button"
												class="rounded border border-field min-h-6 px-2 text-sm max-sm:min-h-8 hover:bg-white"
												onclick={() => (opened = null)}>{t('study-details-close')}</button
											>
										</div>
										<dl class="mt-2 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
											<dt class="text-muted">{t('study-details-value')}</dt>
											<dd>{amount(openedCell.exact)} {openedCell.currency}</dd>
											<dt class="text-muted">{t('study-details-source')}</dt>
											<dd>{sourceName(openedCell)}</dd>
											<dt class="text-muted">{t('study-details-date')}</dt>
											<dd>{shortMoment(openedCell.at)}</dd>
											<dt class="text-muted">{t('study-details-author')}</dt>
											<dd>{openedCell.author ?? none()}</dd>
											<dt class="text-muted">{t('study-details-earlier')}</dt>
											<dd>
												{#if openedCell.earlier.length === 0}
													{t('study-details-no-earlier')}
												{:else}
													<ul>
														{#each openedCell.earlier as earlier (earlier.revision)}
															<li>
																{t('study-details-earlier-value', {
																	value: amount(earlier.value),
																	currency: earlier.currency,
																	date: shortMoment(earlier.at),
																	name: earlier.author ?? none()
																})}
															</li>
														{/each}
													</ul>
												{/if}
											</dd>
										</dl>
									</section>
								{/if}
							</div>
						{/if}
					{:else if !f}
						<p>{t('study-figures-unavailable')}</p>
					{:else if section.number === 2}
						<table class="w-full border-collapse">
							<thead class="border-b border-line">
								<tr>
									<th scope="col" class="px-2 py-1 text-left font-medium">{t('study-year')}</th>
									<th scope="col" class={th}>{t('study-s2-a')}</th>
									<th scope="col" class={th}>{t('study-s2-b')}</th>
								</tr>
							</thead>
							<tbody class="divide-y divide-line">
								{#each f.s2.rows as row (row.year)}
									<tr>
										<th scope="row" class="px-2 py-1 text-left font-medium">{row.year}</th>
										<td class={td}>{n(row.a)}</td>
										<td class={td}>{n(row.b)}</td>
									</tr>
								{/each}
								<tr>
									<th scope="row" class="px-2 py-1 text-left font-medium">
										{t('study-average')}
									</th>
									<td class={td}>
										{n(f.s2.avg_a)}
										<span class="block text-xs text-muted">{t('study-years', { years: f.s2.avg_a_years })}</span>
									</td>
									<td class={td}>
										{n(f.s2.avg_b)}
										<span class="block text-xs text-muted">{t('study-years', { years: f.s2.avg_b_years })}</span>
									</td>
								</tr>
								<tr>
									<th scope="row" class="px-2 py-1 text-left font-medium">{t('study-trend')}</th>
									<td class={td}>{trendText(f.s2.trend_a)}</td>
									<td class={td}>{trendText(f.s2.trend_b)}</td>
								</tr>
							</tbody>
						</table>
						<p class="mt-2 text-muted">{t('study-s2-legend')}</p>
					{:else if section.number === 3}
						<table class="w-full border-collapse">
							<thead class="border-b border-line">
								<tr>
									<th scope="col" class="px-2 py-1 text-left font-medium">{t('study-year')}</th>
									<th scope="col" class={th}>{t('study-s3-a')}</th>
									<th scope="col" class={th}>{t('study-s3-b')}</th>
									<th scope="col" class={th}>{t('study-s3-c')}</th>
									<th scope="col" class={th}>{t('study-s3-d')}</th>
									<th scope="col" class={th}>{t('study-s3-e')}</th>
									<th scope="col" class={th}>{t('study-s3-f')}</th>
									<th scope="col" class={th}>{t('study-s3-g')}</th>
									<th scope="col" class={th}>{t('study-s3-h')}</th>
								</tr>
							</thead>
							<tbody class="divide-y divide-line">
								{#each f.s3.rows as row (row.year)}
									<tr>
										<th scope="row" class="px-2 py-1 text-left font-medium">{row.year}</th>
										<td class={td}>{n(row.a)}</td>
										<td class={td}>{n(row.b)}</td>
										<td class={td}>{n(row.c)}</td>
										<td class={td}>{n(row.d)}</td>
										<td class={td}>{n(row.e)}</td>
										<td class={td}>{n(row.f)}</td>
										<td class={td}>{n(row.g)}</td>
										<td class={td}>{n(row.h)}</td>
									</tr>
								{/each}
								<tr>
									<th scope="row" class="px-2 py-1 text-left font-medium">{t('study-average')}</th>
									<td class={td}></td>
									<td class={td}></td>
									<td class={td}></td>
									<td class={td}>{n(f.s3.avg_d)}</td>
									<td class={td}>{n(f.s3.avg_e)}</td>
									<td class={td}></td>
									<td class={td}>{n(f.s3.avg_g)}</td>
									<td class={td}>{n(f.s3.avg_h)}</td>
								</tr>
							</tbody>
						</table>
						{#if study.figures}
							<PeChart
								s3={f.s3}
								frame={{
									s3: study.figures.s3,
									values: {
										judged_avg_high_pe: study.judgment.values.judged_avg_high_pe,
										judged_avg_low_pe: study.judgment.values.judged_avg_low_pe
									}
								}}
								values={{
									judged_avg_high_pe: lineValue('judged_avg_high_pe'),
									judged_avg_low_pe: lineValue('judged_avg_low_pe')
								}}
								{editing}
								names={{
									judged_avg_high_pe: judgmentName('judged_avg_high_pe'),
									judged_avg_low_pe: judgmentName('judged_avg_low_pe')
								}}
								onmove={moveLine}
								onsettle={settleLine}
							/>
							{@render lineFields(['judged_avg_high_pe', 'judged_avg_low_pe'])}
						{/if}
						<dl class="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
							<dt>{t('study-s3-average-pe')}</dt>
							<dd>{n(f.s3.avg_pe)}</dd>
							<dt>{t('study-s3-current-pe')}</dt>
							<dd>{n(f.s3.current_pe)}</dd>
							<dt>{t('study-s3-relative-value')}</dt>
							<dd>{pct(f.s3.relative_value)}</dd>
						</dl>
					{:else if section.number === 4}
						<dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
							<dt>{t('study-s4-a')}</dt>
							<dd>
								{t('study-s4-a-value', {
									pe: n(f.s4.high_pe),
									eps: n(f.s4.high_eps),
									high: n(f.s4.forecast_high)
								})}
							</dd>
							<dt>{t('study-s4-b')}</dt>
							<dd>
								<ul>
									<li>{t('study-s4-b-a', { pe: n(f.s4.low_pe), eps: n(f.s4.low_eps), value: n(f.s4.candidates.a) })}{f.s4.option === 'a' ? ` · ${t('study-s4-chosen')}` : ''}</li>
									<li>{t('study-s4-b-b', { value: n(f.s4.candidates.b) })}{f.s4.option === 'b' ? ` · ${t('study-s4-chosen')}` : ''}</li>
									<li>{t('study-s4-b-c', { value: n(f.s4.candidates.c) })}{f.s4.option === 'c' ? ` · ${t('study-s4-chosen')}` : ''}</li>
									<li>{t('study-s4-b-d', { value: n(f.s4.candidates.d) })}{f.s4.option === 'd' ? ` · ${t('study-s4-chosen')}` : ''}</li>
								</ul>
							</dd>
							<dt>{t('study-s4-low')}</dt>
							<dd>{n(f.s4.forecast_low)}</dd>
							<dt>{t('study-s4-c')}</dt>
							<dd>
								{#if f.s4.zones}
									{t('study-s4-c-value', {
										low: amount(f.s4.zones.low),
										lower: amount(f.s4.zones.buy_top),
										upper: amount(f.s4.zones.hold_top),
										high: amount(f.s4.zones.high)
									})}
								{:else}
									{t('study-s4-c-none')}
								{/if}
							</dd>
							<dt>{t('study-s4-d')}</dt>
							<dd>{ratioText(f.s4.ratio)}</dd>
							<dt>{t('study-s4-e')}</dt>
							<dd>{pct(f.s4.target)}</dd>
							{#if shown?.verdict?.criteria}
								{@const criteria = shown.verdict.criteria}
								<!-- E03-REQ-103 — the four criteria, stated as facts. -->
								<dt>{t('criteria-title')}</dt>
								<dd>
									<ul>
										{#each CRITERIA as criterion (criterion)}
											<li>
												{t('criterion-of', {
													criterion: criterionName(criterion),
													value: criterionText(criteria[criterion])
												})}
											</li>
										{/each}
									</ul>
								</dd>
							{/if}
						</dl>
					{:else}
						<dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
							<dt>{t('study-s5-present-yield')}</dt>
							<dd>{pct(f.s5.present_yield)}</dd>
							<dt>{t('study-s5-average-yield')}</dt>
							<dd>{pct(f.s5.avg_yield)}</dd>
							<dt>{t('study-s5-average-eps')}</dt>
							<dd>{n(f.s5.avg_eps)}</dd>
							<dt>{t('study-s5-average-dividend')}</dt>
							<dd>{n(f.s5.avg_dividend)}</dd>
							<dt>{t('study-s5-appreciation')}</dt>
							<dd>{pct(f.s5.appreciation)}</dd>
							<dt>{t('study-s5-annual-appreciation')}</dt>
							<dd>{pct(f.s5.annual_appreciation)}</dd>
							<dt>{t('study-s5-total-return')}</dt>
							<dd>{pct(f.s5.total_return)}</dd>
						</dl>
					{/if}
				</div>
			{/if}
			</div>
		</section>
	{/each}

	<div class="max-sm:hidden">
		<History
			study={study.id}
			{editing}
			{decimal}
			{judgmentName}
			{figureName}
			{optionName}
			copy={copyValue}
			mark={`${study.version}:${study.notes.map((n) => `${n.id}${n.withdrawal ? '-' : ''}`).join()}`}
		/>
	</div>
{:else if !refusal}
	<p role="status" class="py-10 text-center text-muted">{t('loading')}</p>
{/if}

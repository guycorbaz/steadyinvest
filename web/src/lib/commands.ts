// Calls to the server. A refusal carries a code and its values, never a sentence.
import { hasText, t, type Language } from './text.svelte';

export type AccessLevel = 'read_only' | 'studies' | 'administrator';
export const ACCESS_LEVELS: AccessLevel[] = ['read_only', 'studies', 'administrator'];
export type Member = {
	name: string;
	access_level: AccessLevel;
	language: Language;
	must_change_password: boolean;
};
export type Installation = { version: string; needs_setup: boolean; member: Member | null };

export class Refusal extends Error {
	constructor(
		readonly code: string,
		readonly params: Record<string, string | number> = {}
	) {
		super(code);
	}

	/** The sentence, in the language of the moment. */
	text(): string {
		const id = `error-${this.code.replaceAll('_', '-')}`;
		return hasText(id) ? t(id, this.params) : t('error-internal');
	}
}

// Longer than the server itself waits: past it, nobody answers any more.
const WAIT_MS = 35_000;

async function ask<T>(method: string, path: string, body?: unknown): Promise<T> {
	let response: Response;
	try {
		response = await fetch(`/app/${path}`, {
			method,
			headers: body === undefined ? {} : { 'content-type': 'application/json' },
			body: body === undefined ? undefined : JSON.stringify(body),
			signal: AbortSignal.timeout(WAIT_MS)
		});
	} catch {
		throw new Refusal('server_unreachable');
	}
	if (response.status === 204) return undefined as T;
	let answer;
	try {
		answer = await response.json();
	} catch {
		// Not this server's answer: a proxy speaks for it.
		throw new Refusal('server_unreachable');
	}
	if (!response.ok) throw new Refusal(answer.code ?? 'internal', answer.params);
	return answer;
}

export const readInstallation = () => ask<Installation>('GET', 'state');
export const signIn = (name: string, password: string) =>
	ask<{ member: Member }>('POST', 'sign-in', { name, password });
export const signOut = () => ask<void>('POST', 'sign-out');
export const setUp = (code: string, name: string, password: string, language: Language) =>
	ask<{ member: Member }>('POST', 'setup', { code, name, password, language });
export const saveLanguage = (language: Language) => ask<void>('PUT', 'language', { language });
export const changePassword = (current: string | null, password: string) =>
	ask<void>('PUT', 'password', { current, password });

export type ListedMember = {
	id: string;
	name: string;
	access_level: AccessLevel;
	closed: boolean;
	you: boolean;
};
export const readMembers = () => ask<{ members: ListedMember[] }>('GET', 'members');
export const createMember = (name: string, access_level: AccessLevel) =>
	ask<{ name: string; temporary_password: string }>('POST', 'members', { name, access_level });
export const saveAccessLevel = (id: string, access_level: AccessLevel) =>
	ask<void>('PUT', `members/${id}/access-level`, { access_level });
export const resetPassword = (id: string) =>
	ask<{ temporary_password: string }>('POST', `members/${id}/password`);
export const closeMember = (id: string) => ask<void>('POST', `members/${id}/close`);

export type MailSettings = {
	host: string;
	port: number;
	encryption: string;
	user: string;
	sender: string;
};
export const readMail = () =>
	ask<{ settings: MailSettings | null; password_set: boolean }>('GET', 'mail');
/** With an empty password, the saved one stays. */
export const saveMail = (settings: MailSettings & { password: string }) =>
	ask<void>('PUT', 'mail', settings);
export const sendTestMail = (to: string) => ask<void>('POST', 'mail/test', { to });

export type BackupFile = { name: string; kind: string; at: string; bytes: number };
export type BackupState = {
	last: { at: string; reason: string | null } | null;
	files: BackupFile[];
	folder_reason: string | null;
};
export const readBackups = () => ask<BackupState>('GET', 'backups');
export const requestBackup = () => ask<{ name: string }>('POST', 'backups');
export const backupAddress = (name: string) => `/app/backups/${encodeURIComponent(name)}`;

/** Of the key, only whether one is saved. */
export const readProvider = () => ask<{ key_saved: boolean }>('GET', 'provider');
export const saveProviderKey = (key: string) => ask<void>('PUT', 'provider', { key });

/** A company as the provider names it; `null` for what it does not say. */
export type Company = {
	name: string | null;
	exchange: string | null;
	quote_currency: string;
	statement_currency: string | null;
};
/** Decimals travel as strings: the browser calculates nothing. */
export type WatchedSecurity = {
	symbol: string;
	company: Company | null;
	price: { value: string; currency: string; date: string } | null;
	zone: string | null;
	followed_by: string;
	followed_at: string;
};
export const lookUp = (ticker: string) =>
	ask<Company & { symbol: string }>('POST', 'securities/fetch', { ticker });
export const readWatchlist = () => ask<{ securities: WatchedSecurity[] }>('GET', 'watchlist');
export const follow = (ticker: string) => ask<void>('POST', 'watchlist', { ticker });
export const stopFollowing = (ticker: string) =>
	ask<void>('POST', 'watchlist/remove', { ticker });

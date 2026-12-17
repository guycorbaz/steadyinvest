// Calls to the server. A refusal carries a code and its values, never a sentence.
import { hasText, t, type Language } from './text.svelte';

export type AccessLevel = 'read_only' | 'studies' | 'administrator';
export type Member = { name: string; access_level: AccessLevel; language: Language };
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

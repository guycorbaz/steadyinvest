import { Refusal } from './commands';

/** The server decides; this number is only the hint shown before. */
export const PASSWORD_MIN = 12;

/** The server sees one password only: the comparison belongs here. */
export function checkTwice(password: string, again: string): void {
	if (password !== again) throw new Refusal('passwords_differ');
}

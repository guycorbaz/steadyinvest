<script lang="ts">
	import '../app.css';
	import { page } from '$app/state';
	import { onMount, type Snippet } from 'svelte';
	import LanguageChoice from '#lib/LanguageChoice.svelte';
	import OwnPassword from '#lib/OwnPassword.svelte';
	import { asRefusal, session } from '#lib/session.svelte.ts';
	import SetUp from '#lib/SetUp.svelte';
	import SignIn from '#lib/SignIn.svelte';
	import { language, t } from '#lib/text.svelte.ts';

	let { children }: { children: Snippet } = $props();

	onMount(() => session.read());
	$effect(() => {
		document.documentElement.lang = language();
	});

	// The form that had the focus is gone: a screen reader goes on from the new page.
	function welcome(main: HTMLElement) {
		if (!session.arrived) return;
		session.arrived = false;
		main.focus();
	}

	const links = $derived([
		...(session.installation?.member?.access_level === 'administrator'
			? [
					{ href: '/accounts', text: t('menu-accounts') },
					{ href: '/mail', text: t('menu-mail') }
				]
			: []),
		{ href: '/account', text: t('menu-own-account') }
	]);

	async function signOut() {
		session.notice = null;
		try {
			await session.leave();
		} catch (e) {
			session.notice = asRefusal(e);
		}
	}
</script>

{#if session.refusal}
	<main class="mx-auto max-w-sm space-y-4 px-4 py-20 text-center">
		<p role="alert">{session.refusal.text()}</p>
		<button
			type="button"
			onclick={() => session.read()}
			class="rounded bg-primary px-4 py-2 font-medium text-white hover:bg-primary-dark"
		>
			{t('try-again')}
		</button>
	</main>
{:else if !session.installation}
	<p role="status" class="py-20 text-center text-muted">{t('loading')}</p>
{:else if session.installation.needs_setup}
	<SetUp />
{:else if !session.installation.member}
	<SignIn />
{:else if session.installation.member.must_change_password}
	<OwnPassword />
{:else}
	<div class="flex min-h-screen flex-col">
		<header class="border-b border-line bg-white">
			<div class="mx-auto flex max-w-5xl flex-wrap items-center gap-x-4 gap-y-2 px-4 py-3">
				<a href="/" class="text-lg font-semibold text-primary">{t('app-name')}</a>
				<nav aria-label={t('menu')} class="mr-auto flex flex-wrap gap-x-4 gap-y-1 text-sm">
					{#each links as link (link.href)}
						<a
							href={link.href}
							aria-current={page.url.pathname === link.href ? 'page' : undefined}
							class="underline-offset-4 hover:underline aria-[current=page]:font-semibold aria-[current=page]:text-primary"
						>
							{link.text}
						</a>
					{/each}
				</nav>
				{#if session.notice}
					<p role="alert" class="text-sm text-error">{session.notice.text()}</p>
				{/if}
				<LanguageChoice />
				<span class="max-w-60 truncate text-sm">{session.installation.member.name}</span>
				<button
					type="button"
					onclick={signOut}
					class="rounded border border-field px-3 py-1 text-sm hover:bg-surface"
				>
					{t('sign-out')}
				</button>
			</div>
		</header>
		<main tabindex="-1" {@attach welcome} class="mx-auto w-full max-w-5xl flex-1 px-4 py-8 outline-none">{@render children()}</main>
		<footer
			class="mx-auto flex w-full max-w-5xl flex-wrap justify-between gap-2 px-4 py-6 text-sm text-muted"
		>
			<span>{t('app-notice')}</span>
			<span>{t('app-version', { version: session.installation.version })}</span>
		</footer>
	</div>
{/if}
